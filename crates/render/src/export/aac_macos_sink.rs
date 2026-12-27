//! macOS-native streaming AAC / M4A export sink via AudioToolbox `ExtAudioFile`.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr::{null, null_mut};

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::AudioExportFormat;

use super::aac_macos_ffi::{
    cf_url_from_path, os_err, select_applicable_bitrate, AudioBuffer, AudioBufferList1,
    AudioConverterSetProperty, AudioStreamBasicDescription, CFRelease, ExtAudioFileCreateWithURL,
    ExtAudioFileDispose, ExtAudioFileGetProperty, ExtAudioFileSetProperty, ExtAudioFileWrite,
    K_AUDIO_CONVERTER_ENCODE_BIT_RATE, K_AUDIO_FILE_AAC_ADTS_TYPE, K_AUDIO_FILE_FLAGS_ERASE_FILE,
    K_AUDIO_FILE_M4A_TYPE, K_AUDIO_FORMAT_FLAGS_FLOAT_PACKED, K_AUDIO_FORMAT_LINEAR_PCM,
    K_AUDIO_FORMAT_MPEG4_AAC, K_EXT_AUDIO_FILE_PROP_AUDIO_CONVERTER,
    K_EXT_AUDIO_FILE_PROP_CLIENT_DATA_FORMAT, K_EXT_AUDIO_FILE_PROP_CONVERTER_CONFIG,
};
use super::atomic::TempOutputFile;

const DEFAULT_AAC_BITRATE_KBPS: u32 = 192;

pub struct AacMacOsExportSink {
    temp: Option<TempOutputFile>,
    ext_file: *mut c_void,
    interleaved: Vec<f32>,
    total_frames: u64,
}

impl AacMacOsExportSink {
    pub fn create(
        path: &Path,
        format: AudioExportFormat,
        sample_rate: u32,
        bitrate_kbps: Option<u32>,
    ) -> Result<Self, OxitoneError> {
        let file_type = match format {
            AudioExportFormat::M4a => K_AUDIO_FILE_M4A_TYPE,
            AudioExportFormat::Aac => K_AUDIO_FILE_AAC_ADTS_TYPE,
            _ => {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "AacMacOsExportSink requires M4a or Aac format",
                    path.display().to_string(),
                ));
            }
        };
        let temp = TempOutputFile::prepare(path)?;
        let cf_url = cf_url_from_path(path, temp.temp_path())?;

        let file_asbd = AudioStreamBasicDescription {
            m_sample_rate: f64::from(sample_rate),
            m_format_id: K_AUDIO_FORMAT_MPEG4_AAC,
            m_frames_per_packet: 1024,
            m_channels_per_frame: 2,
            ..Default::default()
        };
        let mut ext_file: *mut c_void = null_mut();
        let create_status = unsafe {
            ExtAudioFileCreateWithURL(
                cf_url,
                file_type,
                &file_asbd,
                null(),
                K_AUDIO_FILE_FLAGS_ERASE_FILE,
                &mut ext_file,
            )
        };
        unsafe { CFRelease(cf_url) };
        if create_status != 0 || ext_file.is_null() {
            return Err(os_err(path, "ExtAudioFileCreateWithURL", create_status));
        }

        let sink = Self {
            temp: Some(temp),
            ext_file,
            interleaved: Vec::new(),
            total_frames: 0,
        };

        let client_asbd = AudioStreamBasicDescription {
            m_sample_rate: f64::from(sample_rate),
            m_format_id: K_AUDIO_FORMAT_LINEAR_PCM,
            m_format_flags: K_AUDIO_FORMAT_FLAGS_FLOAT_PACKED,
            m_bytes_per_packet: 8,
            m_frames_per_packet: 1,
            m_bytes_per_frame: 8,
            m_channels_per_frame: 2,
            m_bits_per_channel: 32,
            m_reserved: 0,
        };
        let fmt_status = unsafe {
            ExtAudioFileSetProperty(
                sink.ext_file,
                K_EXT_AUDIO_FILE_PROP_CLIENT_DATA_FORMAT,
                size_of::<AudioStreamBasicDescription>() as u32,
                &client_asbd as *const _ as *const c_void,
            )
        };
        if fmt_status != 0 {
            return Err(os_err(path, "set ClientDataFormat", fmt_status));
        }

        let mut converter: *mut c_void = null_mut();
        let mut conv_size = size_of::<*mut c_void>() as u32;
        let conv_status = unsafe {
            ExtAudioFileGetProperty(
                sink.ext_file,
                K_EXT_AUDIO_FILE_PROP_AUDIO_CONVERTER,
                &mut conv_size,
                &mut converter as *mut *mut c_void as *mut c_void,
            )
        };
        if conv_status == 0 && !converter.is_null() {
            let target_bps = bitrate_kbps
                .unwrap_or(DEFAULT_AAC_BITRATE_KBPS)
                .clamp(8, 320)
                * 1000;
            if let Some(clamped) = select_applicable_bitrate(converter, target_bps) {
                let set_status = unsafe {
                    AudioConverterSetProperty(
                        converter,
                        K_AUDIO_CONVERTER_ENCODE_BIT_RATE,
                        size_of::<u32>() as u32,
                        &clamped as *const u32 as *const c_void,
                    )
                };
                if set_status == 0 {
                    let null_cfg: *const c_void = null();
                    let cfg_status = unsafe {
                        ExtAudioFileSetProperty(
                            sink.ext_file,
                            K_EXT_AUDIO_FILE_PROP_CONVERTER_CONFIG,
                            size_of::<*const c_void>() as u32,
                            &null_cfg as *const *const c_void as *const c_void,
                        )
                    };
                    if cfg_status != 0 {
                        return Err(os_err(path, "set ConverterConfig", cfg_status));
                    }
                }
            }
        }
        Ok(sink)
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        debug_assert_eq!(left.len(), right.len());
        if left.is_empty() {
            return Ok(());
        }
        self.interleaved.clear();
        self.interleaved.reserve(left.len() * 2);
        for (&l, &r) in left.iter().zip(right.iter()) {
            self.interleaved.push(if l.is_finite() {
                l.clamp(-1.0, 1.0)
            } else {
                0.0
            });
            self.interleaved.push(if r.is_finite() {
                r.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
        let buf_list = AudioBufferList1 {
            m_number_buffers: 1,
            m_buffers: [AudioBuffer {
                m_number_channels: 2,
                m_data_byte_size: (self.interleaved.len() * size_of::<f32>()) as u32,
                m_data: self.interleaved.as_mut_ptr() as *mut c_void,
            }],
        };
        let status = unsafe { ExtAudioFileWrite(self.ext_file, left.len() as u32, &buf_list) };
        if status != 0 {
            let dest = self.temp.as_ref().expect("temp present").dest_path();
            return Err(os_err(dest, "ExtAudioFileWrite", status));
        }
        self.total_frames += left.len() as u64;
        Ok(())
    }

    pub fn frames(&self) -> u64 {
        self.total_frames
    }

    pub fn finish(mut self) -> Result<u64, OxitoneError> {
        let temp = self.temp.take().expect("temp present");
        let frames = self.total_frames;
        let ptr = self.ext_file;
        self.ext_file = null_mut();
        if !ptr.is_null() {
            let status = unsafe { ExtAudioFileDispose(ptr) };
            if status != 0 {
                return Err(os_err(temp.dest_path(), "ExtAudioFileDispose", status));
            }
        }
        temp.commit()?;
        Ok(frames)
    }
}

impl Drop for AacMacOsExportSink {
    fn drop(&mut self) {
        if !self.ext_file.is_null() {
            unsafe {
                ExtAudioFileDispose(self.ext_file);
            }
            self.ext_file = null_mut();
        }
    }
}
