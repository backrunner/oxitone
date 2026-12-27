//! Offline WAV/audio export types and `render_wav` entrypoint delegating to [`crate::render_audio`].

use std::path::PathBuf;

use oxitone_core::wire::{AudioExportFormat, ProjectSnapshot, RenderFormatTarget, ResampleQuality};
use oxitone_core::OxitoneError;
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::render_audio::render_audio;
use crate::transport::RangePoint;
use crate::wav::WavBitDepth;

/// Render range endpoint (`bar`/`beat`/timecode/`marker`, 四选一).
pub type RenderPoint = RangePoint;

/// Export bit depth (`float32` default).
pub type BitDepth = WavBitDepth;

impl BitDepth {
    pub(crate) fn into_wire(self) -> Option<oxitone_core::wire::BitDepth> {
        Some(match self {
            Self::Pcm16 => oxitone_core::wire::BitDepth::Pcm16,
            Self::Pcm24 => oxitone_core::wire::BitDepth::Pcm24,
            Self::Float32 => oxitone_core::wire::BitDepth::Float32,
        })
    }
}

/// Dither mode for 16/24-bit export (default TPDF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherMode {
    Tpdf,
    None,
}

impl DitherMode {
    pub(crate) fn into_wire(self) -> Option<oxitone_core::wire::Dither> {
        Some(match self {
            Self::Tpdf => oxitone_core::wire::Dither::Tpdf,
            Self::None => oxitone_core::wire::Dither::None,
        })
    }
}

/// Stem grouping (default `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemMode {
    None,
    MixerChannels,
    Tracks,
}

/// Offline export options (`renderWav` / `renderAudio`).
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Output file (`stems: none`) or output directory (stems).
    pub path: PathBuf,
    pub start: Option<RenderPoint>,
    pub end: Option<RenderPoint>,
    pub sample_rate: Option<u32>,
    pub block_size: Option<u32>,
    pub tail_seconds: Option<f64>,
    pub respect_solo: bool,
    pub seed: Option<u64>,
    pub bit_depth: BitDepth,
    pub dither: DitherMode,
    pub stems: StemMode,
    pub include_metronome: bool,
    /// Click level when `include_metronome` is set (default 0.5).
    pub metronome_level: Option<f32>,
    /// Master limiter/clip protection (default on).
    pub master_limiter: bool,
    /// Single-target export format (`None` defaults to `AudioExportFormat::Wav`).
    pub format: Option<AudioExportFormat>,
    /// Optional multi-format targets rendered in one graph pass.
    pub formats: Vec<RenderFormatTarget>,
    /// Target constant bitrate (kbps) for MP3 / AAC / M4A.
    pub bitrate_kbps: Option<u32>,
    /// Encoder VBR quality (`-0.2..=1.0` for Ogg Vorbis; `0..=9` for MP3 VBR).
    pub quality: Option<f64>,
    /// FLAC compression level (`0..=8`, default `5`).
    pub compression_level: Option<u8>,
    /// Sample-preparation resampling quality (`None` defaults to `Sinc256`).
    pub resample_quality: Option<ResampleQuality>,
    /// Host `setParameter` events applied to the compiled graph.
    pub parameter_events: Vec<crate::params::ParameterEventInput>,
}

impl RenderOptions {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            start: None,
            end: None,
            sample_rate: None,
            block_size: None,
            tail_seconds: None,
            respect_solo: false,
            seed: None,
            bit_depth: BitDepth::Float32,
            dither: DitherMode::Tpdf,
            stems: StemMode::None,
            include_metronome: false,
            metronome_level: None,
            master_limiter: true,
            format: None,
            formats: Vec::new(),
            bitrate_kbps: None,
            quality: None,
            compression_level: None,
            resample_quality: None,
            parameter_events: Vec::new(),
        }
    }
}

/// Per-file loudness report entry.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderFileReport {
    pub path: String,
    pub format: AudioExportFormat,
    pub sample_rate: u32,
    /// Stem entity ID; `None` for the master file.
    pub stem: Option<String>,
    pub duration_seconds: f64,
    pub peak_dbfs: f64,
    pub true_peak_dbfs: f64,
    pub integrated_lufs: f64,
}

/// Export report (04-api-contracts.md §RenderReport).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderReport {
    pub files: Vec<RenderFileReport>,
    pub graph_latency_frames: u64,
}

/// Compile the graph and export WAV (or configured audio) file(s).
pub fn render_wav(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
) -> Result<RenderReport, OxitoneError> {
    render_audio(snapshot, registry, samples, options)
}
