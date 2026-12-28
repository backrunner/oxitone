//! HAL output stream over `AudioDeviceCreateIOProcID`. The IOProc callback
//! pulls already-device-native interleaved f32 frames from the `pull`
//! closure (owned by `oxitone-render`'s realtime engine) and copies them
//! into the output buffer list. Per 03-audio-runtime-spec.md §Realtime
//! callback 不变量 the callback does no allocation, locking, clock reads,
//! or format conversion — the worker side of `pull` renders and converts,
//! so the only per-callback work here is a bounded copy (plus a one-time
//! FTZ/DAZ enable on the callback thread, 03 §CPU 尖峰防线).

use std::sync::mpsc::Sender;

use crate::callback::{io_proc, CallbackState};
use crate::format::{configure_format, preferred_stereo};
use coreaudio_sys::{
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceID, AudioDeviceIOProcID,
    AudioDeviceStart, AudioDeviceStop,
};
use oxitone_core::error::{codes, OxitoneError};

use crate::device;
use crate::events::{DeviceEvent, ListenerGuard};

/// Frame producer invoked from the HAL callback. Must fill the whole
/// interleaved f32 slice (zero-filling on underrun); runs under the
/// realtime callback invariants.
pub type Pull = Box<dyn FnMut(&mut [f32]) + Send + 'static>;

/// What the session asks for; negotiation may fall back with diagnostics.
pub struct StreamRequest {
    pub device: AudioDeviceID,
    /// `deviceRatePolicy: 'adapt-device'` — set the device nominal rate to
    /// the project rate. System-wide effect while it holds (03 §低延迟和
    /// 设备); failure falls back to resampling with a diagnostic.
    pub adapt_sample_rate: Option<f64>,
    /// Target buffer frame size (project `blockSize`, typically 128).
    pub target_buffer_frames: u32,
    /// Hard lower bound from the spec (64).
    pub min_buffer_frames: u32,
    /// Device-change events are forwarded here for the monitor thread.
    pub events: Sender<DeviceEvent>,
}

/// Negotiated stream configuration (input to ring-depth and latency math).
#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub device: AudioDeviceID,
    pub sample_rate: f64,
    pub frames_per_slice: u32,
    pub channels: u32,
    /// Zero-based preferred L/R outputs, if advertised by the device.
    pub preferred_stereo: Option<[usize; 2]>,
    pub device_latency_frames: u32,
    pub safety_offset_frames: u32,
    /// False when `adapt-device` failed and the worker must resample.
    pub rate_adapted: bool,
    /// Human-readable fallback notes (surfaced as diagnostics).
    pub diagnostics: Vec<String>,
}

fn device_unavailable(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::DEVICE_UNAVAILABLE, message)
}

fn adapt_rate(
    request: &StreamRequest,
    diagnostics: &mut Vec<String>,
) -> Result<bool, OxitoneError> {
    let Some(project_rate) = request.adapt_sample_rate else {
        return Ok(false);
    };
    let current = device::nominal_sample_rate(request.device)?;
    if current == project_rate {
        return Ok(true);
    }
    if !device::supports_rate(request.device, project_rate) {
        diagnostics.push(format!(
            "device does not support {project_rate} Hz natively; falling back to resample"
        ));
        return Ok(false);
    }
    match device::set_nominal_sample_rate(request.device, project_rate) {
        Ok(()) => Ok(true),
        Err(status) => {
            diagnostics.push(format!(
                "failed to set device nominal rate to {project_rate} Hz (OSStatus {status}); falling back to resample"
            ));
            Ok(false)
        }
    }
}

fn negotiate_buffer_frames(
    request: &StreamRequest,
    diagnostics: &mut Vec<String>,
) -> Result<u32, OxitoneError> {
    let (min, max) = device::buffer_frame_size_range(request.device);
    let floor = min.max(request.min_buffer_frames);
    if max < floor {
        return Err(device_unavailable(
            "device buffer range is below the minimum supported size",
        ));
    }
    let target = request.target_buffer_frames.clamp(floor, max);
    if device::set_buffer_frame_size(request.device, target).is_ok() {
        return device::buffer_frame_size(request.device);
    }
    let current = device::buffer_frame_size(request.device)?;
    diagnostics.push(format!(
        "failed to set buffer frame size to {target}; keeping device value {current}"
    ));
    Ok(current)
}

/// A device negotiated for output but not yet streaming. Splitting
/// negotiation from `start` lets the caller size the render-ahead ring
/// from the negotiated `StreamInfo` before building the pull closure.
pub struct PreparedStream {
    device: AudioDeviceID,
    info: StreamInfo,
    max_frames: usize,
    events: Sender<DeviceEvent>,
}

impl PreparedStream {
    pub fn prepare(request: StreamRequest) -> Result<Self, OxitoneError> {
        Self::open(request, true)
    }

    /// Re-read a running device after an external clock or slice-size change.
    /// Keep the user's new settings and validate them without any property writes.
    pub fn refresh(request: StreamRequest) -> Result<Self, OxitoneError> {
        Self::open(request, false)
    }

    fn open(request: StreamRequest, negotiate: bool) -> Result<Self, OxitoneError> {
        let mut diagnostics = Vec::new();
        let rate_adapted = negotiate && adapt_rate(&request, &mut diagnostics)?;
        let sample_rate = device::nominal_sample_rate(request.device)?;
        if !sample_rate.is_finite() || sample_rate < 1.0 {
            return Err(device_unavailable("invalid device nominal sample rate"));
        }
        let rate_adapted = rate_adapted && request.adapt_sample_rate == Some(sample_rate);
        let frames_per_slice = if negotiate {
            negotiate_buffer_frames(&request, &mut diagnostics)?
        } else {
            device::buffer_frame_size(request.device)?
        };
        if !(request.min_buffer_frames..=16_384).contains(&frames_per_slice) {
            return Err(device_unavailable("unsupported device buffer size"));
        }
        let channels = device::output_channels(request.device);
        if channels == 0 || channels > u32::MAX / 4 {
            return Err(device_unavailable(
                "output device reports no output channels",
            ));
        }

        configure_format(request.device, channels, sample_rate, negotiate)?;
        let (_, max_frames) = device::buffer_frame_size_range(request.device);
        let max_frames = (max_frames.max(frames_per_slice) as usize).min(16_384);
        Ok(Self {
            device: request.device,
            info: StreamInfo {
                device: request.device,
                sample_rate,
                frames_per_slice,
                channels,
                preferred_stereo: preferred_stereo(request.device, channels),
                device_latency_frames: device::device_latency_frames(request.device),
                safety_offset_frames: device::safety_offset_frames(request.device),
                rate_adapted,
                diagnostics,
            },
            max_frames,
            events: request.events,
        })
    }

    pub fn info(&self) -> &StreamInfo {
        &self.info
    }

    /// Query the CoreAudio IO thread workgroup for this output device, if
    /// exposed by the HAL. Control thread only.
    pub fn io_workgroup(&self) -> Option<crate::workgroup::AudioWorkgroup> {
        crate::workgroup::AudioWorkgroup::for_device(self.device)
    }

    pub fn start(self, pull: Pull) -> Result<OutputStream, OxitoneError> {
        let state = Box::into_raw(Box::new(CallbackState::new(
            pull,
            self.info.channels as usize,
            self.max_frames,
        )));
        let mut proc_id: AudioDeviceIOProcID = None;
        // SAFETY: `state` is a live Box reclaimed in `drop` after the proc
        // is destroyed; `proc_id` is a valid out-pointer.
        let status = unsafe {
            AudioDeviceCreateIOProcID(self.device, Some(io_proc), state as *mut _, &mut proc_id)
        };
        if status != 0 {
            // SAFETY: proc creation failed, so nothing can reference `state`.
            drop(unsafe { Box::from_raw(state) });
            return Err(device_unavailable(format!(
                "AudioDeviceCreateIOProcID failed (OSStatus {status})"
            )));
        }
        let listeners = match ListenerGuard::new(self.device, self.events.clone()) {
            Ok(listeners) => listeners,
            Err(error) => {
                // SAFETY: the proc was created but never started.
                unsafe { AudioDeviceDestroyIOProcID(self.device, proc_id) };
                unsafe { drop(Box::from_raw(state)) };
                return Err(error);
            }
        };
        // SAFETY: `proc_id` was just created for this device.
        let status = unsafe { AudioDeviceStart(self.device, proc_id) };
        if status != 0 {
            // SAFETY: the proc was created above and never started.
            unsafe { AudioDeviceDestroyIOProcID(self.device, proc_id) };
            drop(listeners);
            // SAFETY: the proc is destroyed; nothing references `state`.
            drop(unsafe { Box::from_raw(state) });
            return Err(device_unavailable(format!(
                "AudioDeviceStart failed (OSStatus {status})"
            )));
        }
        Ok(OutputStream {
            device: self.device,
            proc_id,
            state,
            listeners: Some(listeners),
            info: self.info,
        })
    }
}

/// A running HAL output stream. Dropping stops the device proc.
pub struct OutputStream {
    device: AudioDeviceID,
    proc_id: AudioDeviceIOProcID,
    state: *mut CallbackState,
    listeners: Option<ListenerGuard>,
    info: StreamInfo,
}

impl OutputStream {
    pub fn info(&self) -> &StreamInfo {
        &self.info
    }

    /// Query the CoreAudio IO thread workgroup for this output device, if
    /// exposed by the HAL. Control thread only.
    pub fn io_workgroup(&self) -> Option<crate::workgroup::AudioWorkgroup> {
        crate::workgroup::AudioWorkgroup::for_device(self.device)
    }
}

impl Drop for OutputStream {
    fn drop(&mut self) {
        // SAFETY: pairs with the successful create/start in `OutputStream::start`.
        unsafe {
            AudioDeviceStop(self.device, self.proc_id);
            AudioDeviceDestroyIOProcID(self.device, self.proc_id);
        }
        drop(self.listeners.take());
        // SAFETY: the proc is stopped and destroyed, so the callback can no
        // longer run; reclaim the leaked box exactly once.
        drop(unsafe { Box::from_raw(self.state) });
    }
}

// The raw state pointer is only dereferenced by the HAL callback thread
// while the stream is alive; the stream itself is moved between control
// threads only.
unsafe impl Send for OutputStream {}
