//! macOS AudioToolbox and CoreFoundation FFI declarations for AAC / M4A export.

use std::ffi::c_void;
use std::mem::size_of;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use oxitone_core::error::OxitoneError;

use super::atomic::io_err;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct AudioStreamBasicDescription {
    pub(super) m_sample_rate: f64,
    pub(super) m_format_id: u32,
    pub(super) m_format_flags: u32,
    pub(super) m_bytes_per_packet: u32,
    pub(super) m_frames_per_packet: u32,
    pub(super) m_bytes_per_frame: u32,
    pub(super) m_channels_per_frame: u32,
    pub(super) m_bits_per_channel: u32,
    pub(super) m_reserved: u32,
}

#[repr(C)]
pub(super) struct AudioBuffer {
    pub(super) m_number_channels: u32,
    pub(super) m_data_byte_size: u32,
    pub(super) m_data: *mut c_void,
}

#[repr(C)]
pub(super) struct AudioBufferList1 {
    pub(super) m_number_buffers: u32,
    pub(super) m_buffers: [AudioBuffer; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct AudioValueRange {
    pub(super) m_minimum: f64,
    pub(super) m_maximum: f64,
}

pub(super) const K_AUDIO_FILE_M4A_TYPE: u32 = u32::from_be_bytes(*b"m4af");
pub(super) const K_AUDIO_FILE_AAC_ADTS_TYPE: u32 = u32::from_be_bytes(*b"adts");
pub(super) const K_AUDIO_FORMAT_MPEG4_AAC: u32 = u32::from_be_bytes(*b"aac ");
pub(super) const K_AUDIO_FORMAT_LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
pub(super) const K_AUDIO_FORMAT_FLAGS_FLOAT_PACKED: u32 = (1 << 0) | (1 << 3);
pub(super) const K_AUDIO_FILE_FLAGS_ERASE_FILE: u32 = 1;
pub(super) const K_EXT_AUDIO_FILE_PROP_CLIENT_DATA_FORMAT: u32 = u32::from_be_bytes(*b"cfmt");
pub(super) const K_EXT_AUDIO_FILE_PROP_AUDIO_CONVERTER: u32 = u32::from_be_bytes(*b"acnv");
pub(super) const K_EXT_AUDIO_FILE_PROP_CONVERTER_CONFIG: u32 = u32::from_be_bytes(*b"accf");
pub(super) const K_AUDIO_CONVERTER_ENCODE_BIT_RATE: u32 = u32::from_be_bytes(*b"brat");
pub(super) const K_AUDIO_CONVERTER_APPLICABLE_BIT_RATES: u32 = u32::from_be_bytes(*b"aebr");

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    pub(super) fn ExtAudioFileCreateWithURL(
        in_url: *const c_void,
        in_file_type: u32,
        in_stream_desc: *const AudioStreamBasicDescription,
        in_channel_layout: *const c_void,
        in_flags: u32,
        out_ext_audio_file: *mut *mut c_void,
    ) -> i32;
    pub(super) fn ExtAudioFileSetProperty(
        in_ext_audio_file: *mut c_void,
        in_property_id: u32,
        in_property_data_size: u32,
        in_property_data: *const c_void,
    ) -> i32;
    pub(super) fn ExtAudioFileGetProperty(
        in_ext_audio_file: *mut c_void,
        in_property_id: u32,
        io_property_data_size: *mut u32,
        out_property_data: *mut c_void,
    ) -> i32;
    pub(super) fn ExtAudioFileWrite(
        in_ext_audio_file: *mut c_void,
        in_number_frames: u32,
        io_data: *const AudioBufferList1,
    ) -> i32;
    pub(super) fn ExtAudioFileDispose(in_ext_audio_file: *mut c_void) -> i32;
    pub(super) fn AudioConverterGetPropertyInfo(
        in_audio_converter: *mut c_void,
        in_property_id: u32,
        out_size: *mut u32,
        out_writable: *mut u8,
    ) -> i32;
    pub(super) fn AudioConverterGetProperty(
        in_audio_converter: *mut c_void,
        in_property_id: u32,
        io_property_data_size: *mut u32,
        out_property_data: *mut c_void,
    ) -> i32;
    pub(super) fn AudioConverterSetProperty(
        in_audio_converter: *mut c_void,
        in_property_id: u32,
        in_property_data_size: u32,
        in_property_data: *const c_void,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub(super) fn CFURLCreateFromFileSystemRepresentation(
        allocator: *const c_void,
        buffer: *const u8,
        buf_len: isize,
        is_directory: u8,
    ) -> *const c_void;
    pub(super) fn CFRelease(cf: *const c_void);
}

pub(super) fn os_err(path: &Path, stage: &str, status: i32) -> OxitoneError {
    io_err(
        path,
        format!("AudioToolbox {stage} failed (OSStatus {status})"),
    )
}

pub(super) fn cf_url_from_path(
    dest: &Path,
    file_path: &Path,
) -> Result<*const c_void, OxitoneError> {
    let bytes = file_path.as_os_str().as_bytes();
    let cf_url = unsafe {
        CFURLCreateFromFileSystemRepresentation(null(), bytes.as_ptr(), bytes.len() as isize, 0)
    };
    if cf_url.is_null() {
        return Err(io_err(
            dest,
            "CFURLCreateFromFileSystemRepresentation returned null",
        ));
    }
    Ok(cf_url)
}

pub(super) fn select_applicable_bitrate(converter: *mut c_void, target_bps: u32) -> Option<u32> {
    let mut size: u32 = 0;
    let info_status = unsafe {
        AudioConverterGetPropertyInfo(
            converter,
            K_AUDIO_CONVERTER_APPLICABLE_BIT_RATES,
            &mut size,
            null_mut(),
        )
    };
    if info_status != 0 || (size as usize) < size_of::<AudioValueRange>() {
        return None;
    }
    let count = size as usize / size_of::<AudioValueRange>();
    let mut ranges = vec![
        AudioValueRange {
            m_minimum: 0.0,
            m_maximum: 0.0
        };
        count
    ];
    let get_status = unsafe {
        AudioConverterGetProperty(
            converter,
            K_AUDIO_CONVERTER_APPLICABLE_BIT_RATES,
            &mut size,
            ranges.as_mut_ptr() as *mut c_void,
        )
    };
    if get_status != 0 {
        return None;
    }
    let target = f64::from(target_bps);
    let mut best: Option<(f64, u32)> = None;
    for r in ranges {
        if !r.m_minimum.is_finite() || !r.m_maximum.is_finite() || r.m_maximum <= 0.0 {
            continue;
        }
        let lo = r.m_minimum.max(1.0);
        let hi = r.m_maximum.max(lo);
        let clamped = target.clamp(lo, hi);
        let dist = (clamped - target).abs();
        let bps = clamped.round() as u32;
        if best.is_none_or(|(bd, _)| dist < bd) {
            best = Some((dist, bps));
        }
    }
    best.map(|(_, bps)| bps)
}
