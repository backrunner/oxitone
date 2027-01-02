//! Multi-format offline audio export sinks and sample-rate compatibility helpers.

#[cfg(target_os = "macos")]
mod aac_macos_ffi;
#[cfg(target_os = "macos")]
mod aac_macos_sink;
#[cfg(target_os = "macos")]
mod aac_settings;
pub mod atomic;
#[cfg(not(target_family = "wasm"))]
mod flac_sink;
pub(crate) mod isolate;
#[cfg(not(target_family = "wasm"))]
mod mp3_comment;
#[cfg(not(target_family = "wasm"))]
mod mp3_info;
#[cfg(not(target_family = "wasm"))]
mod mp3_sink;
#[cfg(not(target_family = "wasm"))]
pub(crate) mod numbered;
#[cfg(not(target_family = "wasm"))]
mod ogg_sink;
pub mod rate_adapter;
pub mod targets;
pub(crate) mod track_mixdown;
pub(crate) mod track_stems;
mod wav_sink;
pub(crate) mod write;

use std::path::Path;

#[cfg_attr(
    all(target_os = "macos", not(target_family = "wasm")),
    allow(unused_imports)
)]
use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{AudioExportFormat, Dither};

use crate::wav::WavBitDepth;

#[cfg(target_os = "macos")]
use aac_macos_sink::AacMacOsExportSink;
#[cfg(not(target_family = "wasm"))]
use flac_sink::FlacExportSink;
#[cfg(not(target_family = "wasm"))]
use mp3_sink::Mp3ExportSink;
#[cfg(not(target_family = "wasm"))]
use ogg_sink::OggExportSink;
use wav_sink::WavExportSink;

#[cfg(not(target_family = "wasm"))]
pub use flac_sink::flac_rate_fits_frame_header;
pub use rate_adapter::{resolve_target_sample_rate, RateAdapter};

/// File extension for each export format.
pub fn format_extension(format: AudioExportFormat) -> &'static str {
    match format {
        AudioExportFormat::Wav => "wav",
        AudioExportFormat::Flac => "flac",
        AudioExportFormat::Mp3 => "mp3",
        AudioExportFormat::Ogg => "ogg",
        AudioExportFormat::M4a => "m4a",
        AudioExportFormat::Aac => "aac",
    }
}

/// Configuration for opening one [`ExportSink`].
pub struct SinkConfig {
    pub format: AudioExportFormat,
    pub sample_rate: u32,
    pub wav_depth: WavBitDepth,
    pub compression_level: Option<u8>,
    pub bitrate_kbps: Option<u32>,
    pub quality: Option<f64>,
    pub dither_seed: Option<u64>,
    pub serial: i32,
    pub max_block: usize,
}

/// Polymorphic offline streaming audio file sink.
pub enum ExportSink {
    Wav(WavExportSink),
    #[cfg(not(target_family = "wasm"))]
    Flac(FlacExportSink),
    #[cfg(not(target_family = "wasm"))]
    Mp3(Mp3ExportSink),
    #[cfg(not(target_family = "wasm"))]
    Ogg(OggExportSink),
    #[cfg(target_os = "macos")]
    AacMacOs(AacMacOsExportSink),
}

impl ExportSink {
    pub fn create(path: &Path, cfg: &SinkConfig) -> Result<Self, OxitoneError> {
        match cfg.format {
            AudioExportFormat::Wav => Ok(Self::Wav(WavExportSink::create(
                path,
                cfg.sample_rate,
                cfg.wav_depth,
                cfg.dither_seed,
                cfg.max_block,
            )?)),
            AudioExportFormat::Flac => {
                #[cfg(not(target_family = "wasm"))]
                {
                    let bits = match cfg.wav_depth {
                        WavBitDepth::Pcm16 => 16,
                        WavBitDepth::Pcm24 | WavBitDepth::Float32 => 24,
                    };
                    Ok(Self::Flac(FlacExportSink::create(
                        path,
                        cfg.sample_rate,
                        bits,
                        cfg.compression_level.unwrap_or(5),
                        cfg.dither_seed,
                    )?))
                }
                #[cfg(target_family = "wasm")]
                {
                    Err(OxitoneError::with_path(
                        codes::INVALID_PROJECT,
                        "FLAC encoding is unavailable on wasm targets",
                        path.display().to_string(),
                    ))
                }
            }
            AudioExportFormat::Mp3 => {
                #[cfg(not(target_family = "wasm"))]
                {
                    Ok(Self::Mp3(Mp3ExportSink::create(
                        path,
                        cfg.sample_rate,
                        cfg.bitrate_kbps,
                        cfg.quality,
                    )?))
                }
                #[cfg(target_family = "wasm")]
                {
                    Err(OxitoneError::with_path(
                        codes::INVALID_PROJECT,
                        "MP3 encoding is unavailable on wasm targets",
                        path.display().to_string(),
                    ))
                }
            }
            AudioExportFormat::Ogg => {
                #[cfg(not(target_family = "wasm"))]
                {
                    Ok(Self::Ogg(OggExportSink::create(
                        path,
                        cfg.sample_rate,
                        cfg.quality,
                        cfg.serial,
                    )?))
                }
                #[cfg(target_family = "wasm")]
                {
                    Err(OxitoneError::with_path(
                        codes::INVALID_PROJECT,
                        "Ogg Vorbis encoding is unavailable on wasm targets",
                        path.display().to_string(),
                    ))
                }
            }
            AudioExportFormat::M4a | AudioExportFormat::Aac => {
                #[cfg(target_os = "macos")]
                {
                    Ok(Self::AacMacOs(AacMacOsExportSink::create(
                        path,
                        cfg.format,
                        cfg.sample_rate,
                        cfg.bitrate_kbps,
                    )?))
                }
                #[cfg(not(target_os = "macos"))]
                {
                    Err(OxitoneError::with_path(
                        codes::INVALID_PROJECT,
                        "AAC/M4A encoding requires macOS AudioToolbox",
                        path.display().to_string(),
                    ))
                }
            }
        }
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        match self {
            Self::Wav(s) => s.write_block(left, right),
            #[cfg(not(target_family = "wasm"))]
            Self::Flac(s) => s.write_block(left, right),
            #[cfg(not(target_family = "wasm"))]
            Self::Mp3(s) => s.write_block(left, right),
            #[cfg(not(target_family = "wasm"))]
            Self::Ogg(s) => s.write_block(left, right),
            #[cfg(target_os = "macos")]
            Self::AacMacOs(s) => s.write_block(left, right),
        }
    }

    /// Query the writer after target defaults and the float-WAV dither rule.
    pub(crate) fn pcm_encoding(&self) -> Option<(WavBitDepth, Dither)> {
        let (depth, dithered) = match self {
            Self::Wav(s) => s.pcm_encoding(),
            #[cfg(not(target_family = "wasm"))]
            Self::Flac(s) => s.pcm_encoding(),
            #[cfg(not(target_family = "wasm"))]
            _ => return None,
        };
        Some((depth, if dithered { Dither::Tpdf } else { Dither::None }))
    }

    pub(crate) fn flac_streamable_subset(&self) -> Option<bool> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::Flac(s) => Some(s.streamable_subset()),
            _ => None,
        }
    }

    pub(crate) fn target_bitrate_kbps(&self) -> Option<f64> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::Mp3(s) => s.target_kbps.map(f64::from),
            #[cfg(target_os = "macos")]
            Self::AacMacOs(s) => Some(f64::from(s.target_bps) / 1000.0),
            _ => None,
        }
    }

    pub fn frames(&self) -> u64 {
        match self {
            Self::Wav(s) => s.frames(),
            #[cfg(not(target_family = "wasm"))]
            Self::Flac(s) => s.frames(),
            #[cfg(not(target_family = "wasm"))]
            Self::Mp3(s) => s.frames(),
            #[cfg(not(target_family = "wasm"))]
            Self::Ogg(s) => s.frames(),
            #[cfg(target_os = "macos")]
            Self::AacMacOs(s) => s.frames(),
        }
    }

    pub fn finish(self) -> Result<u64, OxitoneError> {
        match self {
            Self::Wav(s) => s.finish(),
            #[cfg(not(target_family = "wasm"))]
            Self::Flac(s) => s.finish(),
            #[cfg(not(target_family = "wasm"))]
            Self::Mp3(s) => s.finish(),
            #[cfg(not(target_family = "wasm"))]
            Self::Ogg(s) => s.finish(),
            #[cfg(target_os = "macos")]
            Self::AacMacOs(s) => s.finish(),
        }
    }
}
