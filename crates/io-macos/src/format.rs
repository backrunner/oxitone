//! Validate every HAL output stream before exposing its buffers as f32.
use crate::{
    device,
    props::{self, address, global},
};
use coreaudio_sys::{
    kAudioDevicePropertyPreferredChannelsForStereo, kAudioDevicePropertyStreams,
    kAudioFormatFlagIsBigEndian, kAudioFormatFlagIsFloat, kAudioFormatFlagIsNonInterleaved,
    kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger, kAudioFormatLinearPCM,
    kAudioObjectPropertyScopeOutput, kAudioStreamPropertyVirtualFormat, AudioDeviceID,
    AudioStreamBasicDescription,
};
use oxitone_core::error::{codes, OxitoneError};

fn unavailable(reason: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::DEVICE_UNAVAILABLE, reason)
}

pub(crate) fn preferred_stereo(device: AudioDeviceID, channels: u32) -> Option<[usize; 2]> {
    let [left, right] = props::get::<[u32; 2]>(
        device,
        &address(
            kAudioDevicePropertyPreferredChannelsForStereo,
            kAudioObjectPropertyScopeOutput,
        ),
    )
    .ok()?;
    // HAL elements are one-based. Zero denotes the main element.
    if left == right || left == 0 || right == 0 || left > channels || right > channels {
        return None;
    }
    Some([(left - 1) as usize, (right - 1) as usize])
}

fn interleaved(channels: u32, rate: f64) -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: rate,
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        mBytesPerPacket: 4 * channels,
        mFramesPerPacket: 1,
        mBytesPerFrame: 4 * channels,
        mChannelsPerFrame: channels,
        mBitsPerChannel: 32,
        mReserved: 0,
    }
}

fn native_float(fmt: &AudioStreamBasicDescription, rate: f64) -> bool {
    let flags = fmt.mFormatFlags;
    let width = if flags & kAudioFormatFlagIsNonInterleaved != 0 {
        1
    } else {
        fmt.mChannelsPerFrame
    };
    fmt.mFormatID == kAudioFormatLinearPCM
        && fmt.mSampleRate == rate
        && fmt.mChannelsPerFrame != 0
        && flags & kAudioFormatFlagIsFloat != 0
        && flags & (kAudioFormatFlagIsBigEndian | kAudioFormatFlagIsSignedInteger) == 0
        && fmt.mBitsPerChannel == 32
        && fmt.mFramesPerPacket == 1
        && width.checked_mul(4) == Some(fmt.mBytesPerFrame)
        && fmt.mBytesPerPacket == fmt.mBytesPerFrame
}

pub(crate) fn configure_format(
    device: AudioDeviceID,
    channels: u32,
    rate: f64,
    negotiate: bool,
) -> Result<(), OxitoneError> {
    let ids = props::get_vec(
        device,
        &address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput),
    )
    .map_err(|s| unavailable(format!("failed to enumerate output streams (OSStatus {s})")))?;
    if ids.is_empty() || !ids.len().is_multiple_of(4) {
        return Err(unavailable("invalid list of output streams"));
    }
    if negotiate && ids.len() == 4 {
        // A device can reject interleaving. Planar float32 is also supported.
        let _ = device::set_stream_format(device, &interleaved(channels, rate));
    }
    let mut total = 0u64;
    for stream in ids.chunks_exact(4) {
        let id = u32::from_ne_bytes(stream.try_into().expect("one AudioStreamID"));
        let fmt = props::get::<AudioStreamBasicDescription>(
            id,
            &global(kAudioStreamPropertyVirtualFormat),
        )
        .map_err(|s| unavailable(format!("failed to read output stream {id} (OSStatus {s})")))?;
        if !native_float(&fmt, rate) {
            return Err(unavailable(format!(
                "expected native float32 PCM at {rate} Hz, got {} Hz, {} bits, flags {:#x}, {} bytes/frame on stream {id}",
                fmt.mSampleRate, fmt.mBitsPerChannel,fmt.mFormatFlags,fmt.mBytesPerFrame)));
        }
        total += u64::from(fmt.mChannelsPerFrame);
    }
    if total != u64::from(channels) {
        return Err(unavailable(
            "device channel count changed while preparing playback",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/format.rs"]
mod tests;
