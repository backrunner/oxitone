//! Offline AAC-LC file encoder configuration. A configured target is part of
//! the export report, so reject missing properties and silent substitutions.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr::{null, null_mut};

use oxitone_core::OxitoneError;

use super::aac_macos_ffi::{
    os_err, AudioConverterGetProperty, AudioConverterGetPropertyInfo, AudioConverterSetProperty,
    AudioValueRange, ExtAudioFileGetProperty, ExtAudioFileSetProperty,
    K_AUDIO_CODEC_BIT_RATE_CONTROL_MODE, K_AUDIO_CODEC_LONG_TERM_AVERAGE,
    K_AUDIO_CONVERTER_APPLICABLE_BIT_RATES, K_AUDIO_CONVERTER_CODEC_QUALITY,
    K_AUDIO_CONVERTER_ENCODE_BIT_RATE, K_AUDIO_CONVERTER_QUALITY_MEDIUM,
    K_EXT_AUDIO_FILE_PROP_AUDIO_CONVERTER, K_EXT_AUDIO_FILE_PROP_CONVERTER_CONFIG,
};
use super::atomic::io_err;

fn check(path: &Path, stage: &str, status: i32) -> Result<(), OxitoneError> {
    if status == 0 {
        Ok(())
    } else {
        Err(os_err(path, stage, status))
    }
}

fn converter(file: *mut c_void, path: &Path) -> Result<*mut c_void, OxitoneError> {
    let mut ptr: *mut c_void = null_mut();
    let mut size = size_of::<*mut c_void>() as u32;
    check(path, "get AudioConverter", unsafe {
        ExtAudioFileGetProperty(
            file,
            K_EXT_AUDIO_FILE_PROP_AUDIO_CONVERTER,
            &mut size,
            (&raw mut ptr).cast(),
        )
    })?;
    if ptr.is_null() || size as usize != size_of::<*mut c_void>() {
        return Err(io_err(path, "missing AAC audio converter"));
    }
    Ok(ptr)
}

fn set(ptr: *mut c_void, path: &Path, id: u32, value: u32) -> Result<(), OxitoneError> {
    check(path, &format!("set property {id:#x}"), unsafe {
        AudioConverterSetProperty(ptr, id, size_of::<u32>() as u32, (&raw const value).cast())
    })
}

fn get(ptr: *mut c_void, path: &Path, id: u32) -> Result<u32, OxitoneError> {
    let mut size = size_of::<u32>() as u32;
    let mut value = 0u32;
    check(path, &format!("get property {id:#x}"), unsafe {
        AudioConverterGetProperty(ptr, id, &mut size, (&raw mut value).cast())
    })?;
    if size as usize != size_of::<u32>() {
        return Err(io_err(
            path,
            format!("invalid AAC property size for {id:#x}"),
        ));
    }
    Ok(value)
}

fn range_count(bytes: u32, capacity: u32) -> Option<usize> {
    let stride = size_of::<AudioValueRange>() as u32;
    (bytes > 0 && bytes <= capacity && bytes.is_multiple_of(stride))
        .then_some((bytes / stride) as usize)
}

fn nearest(ranges: &[AudioValueRange], target: u32) -> Option<u32> {
    let mut best = None;
    for range in ranges {
        let lo = range.m_minimum.ceil();
        let hi = range.m_maximum.floor();
        if !lo.is_finite() || !hi.is_finite() || lo < 1.0 || hi < lo || hi > f64::from(u32::MAX) {
            return None;
        }
        let bps = target.clamp(lo as u32, hi as u32);
        if best.is_none_or(|old| target.abs_diff(bps) < target.abs_diff(old)) {
            best = Some(bps);
        }
    }
    best
}

fn applicable(ptr: *mut c_void, path: &Path, target: u32) -> Result<u32, OxitoneError> {
    let id = K_AUDIO_CONVERTER_APPLICABLE_BIT_RATES;
    let mut size = 0;
    check(path, "query ApplicableEncodeBitRates", unsafe {
        AudioConverterGetPropertyInfo(ptr, id, &mut size, null_mut())
    })?;
    let bad_list = || io_err(path, "missing or malformed AAC bitrate ranges");
    let capacity = size;
    let count = range_count(size, capacity).ok_or_else(bad_list)?;
    let mut ranges = vec![AudioValueRange::default(); count];
    // The byte count must describe whole elements before lending the allocation
    // to Core Audio. Only inspect entries actually returned by the second call.
    check(path, "get ApplicableEncodeBitRates", unsafe {
        AudioConverterGetProperty(ptr, id, &mut size, ranges.as_mut_ptr().cast())
    })?;
    let len = range_count(size, capacity).ok_or_else(bad_list)?;
    nearest(&ranges[..len], target).ok_or_else(bad_list)
}

fn verify(
    path: &Path,
    target: u32,
    mode: u32,
    actual: u32,
    quality: u32,
) -> Result<(), OxitoneError> {
    if mode != K_AUDIO_CODEC_LONG_TERM_AVERAGE
        || actual != target
        || !(K_AUDIO_CONVERTER_QUALITY_MEDIUM..=127).contains(&quality)
    {
        return Err(io_err(path, format!(
            "AAC encoder rejected {target} bps long-term average (mode {mode}, {actual} bps, quality {quality})"
        )));
    }
    Ok(())
}

/// # Safety
/// `file` is an open, exclusively owned ExtAudioFile with a PCM client format.
/// Configure it before the first write. The file owns its converter.
pub(super) unsafe fn configure(
    file: *mut c_void,
    path: &Path,
    target: u32,
) -> Result<u32, OxitoneError> {
    let ptr = converter(file, path)?;
    set(
        ptr,
        path,
        K_AUDIO_CODEC_BIT_RATE_CONTROL_MODE,
        K_AUDIO_CODEC_LONG_TERM_AVERAGE,
    )?;
    let bps = applicable(ptr, path, target)?;
    set(ptr, path, K_AUDIO_CONVERTER_ENCODE_BIT_RATE, bps)?;

    // A null CFArray forces ExtAudioFile to resynchronize the file format.
    let config: *const c_void = null();
    check(path, "set ConverterConfig", unsafe {
        ExtAudioFileSetProperty(
            file,
            K_EXT_AUDIO_FILE_PROP_CONVERTER_CONFIG,
            size_of::<*const c_void>() as u32,
            (&raw const config).cast(),
        )
    })?;
    let current = converter(file, path)?;
    verify(
        path,
        bps,
        get(current, path, K_AUDIO_CODEC_BIT_RATE_CONTROL_MODE)?,
        get(current, path, K_AUDIO_CONVERTER_ENCODE_BIT_RATE)?,
        get(current, path, K_AUDIO_CONVERTER_CODEC_QUALITY)?,
    )?;
    Ok(bps)
}

#[cfg(test)]
#[path = "../../tests/unit/export/aac_settings.rs"]
mod tests;
