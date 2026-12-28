//! Negotiate on open and recheck the active HAL format before enabling the IOProc.
use super::*;
use crate::format::{configure_format, preferred_stereo};
use crate::{device, props};
use coreaudio_sys::kAudioDevicePropertyUsesVariableBufferFrameSizes;

const MAX_SLICE_FRAMES: u32 = 16_384;

fn slice_ceiling(nominal: u32, reported: Option<u32>) -> Result<u32, OxitoneError> {
    let ceiling = reported.unwrap_or(nominal);
    if nominal == 0 || !(nominal..=MAX_SLICE_FRAMES).contains(&ceiling) {
        return Err(device_unavailable("unsupported device callback size"));
    }
    Ok(ceiling)
}

fn max_slice_frames(device: AudioDeviceID, nominal: u32) -> Result<u32, OxitoneError> {
    // The optional property is a frame count, not a Boolean. The settable
    // buffer-size range does not describe the variation during playback.
    let address = props::global(kAudioDevicePropertyUsesVariableBufferFrameSizes);
    let reported = props::has(device, &address)
        .then(|| props::get::<u32>(device, &address))
        .transpose()
        .map_err(|status| {
            device_unavailable(format!(
                "cannot read maximum callback size (OSStatus {status})"
            ))
        })?;
    slice_ceiling(nominal, reported)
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
    if device::buffer_frame_size(request.device)? == target {
        return Ok(target);
    }
    if device::set_buffer_frame_size(request.device, target).is_ok() {
        return device::buffer_frame_size(request.device);
    }
    let current = device::buffer_frame_size(request.device)?;
    diagnostics.push(format!(
        "failed to set buffer frame size to {target}; keeping device value {current}"
    ));
    Ok(current)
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
        if !(request.min_buffer_frames..=MAX_SLICE_FRAMES).contains(&frames_per_slice) {
            return Err(device_unavailable("unsupported device buffer size"));
        }
        let max_frames_per_slice = max_slice_frames(request.device, frames_per_slice)?;
        let channels = device::output_channels(request.device);
        if channels == 0 || channels > u32::MAX / 4 {
            return Err(device_unavailable(
                "output device reports no output channels",
            ));
        }

        let streams = configure_format(request.device, channels, sample_rate, negotiate)?;
        let (_, max_frames) = device::buffer_frame_size_range(request.device);
        let max_frames = max_frames.max(max_frames_per_slice).min(MAX_SLICE_FRAMES) as usize;
        Ok(Self {
            device: request.device,
            info: StreamInfo {
                device: request.device,
                sample_rate,
                frames_per_slice,
                max_frames_per_slice,
                channels,
                preferred_stereo: preferred_stereo(request.device, channels),
                device_latency_frames: device::device_latency_frames(request.device),
                safety_offset_frames: device::safety_offset_frames(request.device),
                rate_adapted,
                diagnostics,
            },
            max_frames,
            streams,
            events: request.events,
        })
    }

    /// Register listeners first. A later change invalidates the callback.
    /// This read closes the gap while the render worker was being primed.
    pub(super) fn validate_current(&self) -> Result<(), OxitoneError> {
        let info = &self.info;
        if device::nominal_sample_rate(self.device)? != info.sample_rate
            || device::buffer_frame_size(self.device)? != info.frames_per_slice
            || max_slice_frames(self.device, info.frames_per_slice)? != info.max_frames_per_slice
            || device::output_channels(self.device) != info.channels
            || preferred_stereo(self.device, info.channels) != info.preferred_stereo
            || configure_format(self.device, info.channels, info.sample_rate, false)?
                != self.streams
        {
            return Err(device_unavailable(
                "output configuration changed while preparing playback",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/stream/prepare.rs"]
mod tests;
