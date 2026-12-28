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
use coreaudio_sys::{
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceID, AudioDeviceIOProcID,
    AudioDeviceStart, AudioDeviceStop,
};
use oxitone_core::error::{codes, OxitoneError};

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

mod prepare;

/// A device negotiated for output but not yet streaming. Splitting
/// negotiation from `start` lets the caller size the render-ahead ring
/// from the negotiated `StreamInfo` before building the pull closure.
pub struct PreparedStream {
    device: AudioDeviceID,
    info: StreamInfo,
    max_frames: usize,
    streams: Vec<u32>,
    events: Sender<DeviceEvent>,
}

impl PreparedStream {
    pub fn info(&self) -> &StreamInfo {
        &self.info
    }

    /// Query the CoreAudio IO thread workgroup for this output device, if
    /// exposed by the HAL. Control thread only.
    pub fn io_workgroup(&self) -> Option<crate::workgroup::AudioWorkgroup> {
        crate::workgroup::AudioWorkgroup::for_device(self.device)
    }

    pub fn start(self, pull: Pull) -> Result<OutputStream, OxitoneError> {
        let state = Box::new(CallbackState::new(
            pull,
            self.info.channels as usize,
            self.max_frames,
        ));
        let listeners = ListenerGuard::new(
            self.device,
            &self.streams,
            self.events.clone(),
            state.invalidated.clone(),
        )?;
        self.validate_current()?;
        let state = Box::into_raw(state);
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
