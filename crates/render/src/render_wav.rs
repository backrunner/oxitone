//! Offline WAV/audio export types and `render_wav` entrypoint delegating to [`crate::render_audio`].

use std::path::PathBuf;

use oxitone_core::wire::{AudioExportFormat, ProjectSnapshot, RenderFormatTarget, ResampleQuality};
use oxitone_core::OxitoneError;
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::render_audio::render_audio;
use crate::transport::RangePoint;
pub use oxitone_core::wire::{
    BitDepth, Dither as DitherMode, OutputPolicy, TrackMixdown, TrackTap,
};

/// Render range endpoint (`bar`/`beat`/timecode/`marker`, 四选一).
pub type RenderPoint = RangePoint;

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
    /// Explicit SDK paths replace by default. Automatic names request numbered takes.
    pub if_exists: OutputPolicy,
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
    /// Write one track alone. Needs `stems: None`.
    pub track: Option<TrackMixdown>,
    pub include_metronome: bool,
    /// Click level when `include_metronome` is set (default 0.5).
    pub metronome_level: Option<f32>,
    /// Master limiter/clip protection (default on).
    pub master_limiter: bool,
    /// Single-target export format (`None` defaults to `AudioExportFormat::Wav`).
    pub format: Option<AudioExportFormat>,
    /// Optional multi-format targets rendered in one graph pass.
    pub formats: Vec<RenderFormatTarget>,
    /// MP3 CBR or AAC long-term average target in kbps.
    pub bitrate_kbps: Option<u32>,
    /// Encoder VBR quality (`-0.2..=1.0` for Ogg Vorbis; `0..=9` for MP3 VBR).
    pub quality: Option<f64>,
    /// FLAC compression level (`0..=8`, default `5`).
    pub compression_level: Option<u8>,
    /// Sample preparation, playback and encoder rate conversion (default `Sinc256`).
    pub resample_quality: Option<ResampleQuality>,
    /// Host `setParameter` events applied to the compiled graph.
    pub parameter_events: Vec<crate::params::ParameterEventInput>,
}

impl RenderOptions {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            if_exists: OutputPolicy::default(),
            start: None,
            end: None,
            sample_rate: None,
            block_size: None,
            tail_seconds: None,
            respect_solo: false,
            seed: None,
            bit_depth: BitDepth::default(),
            dither: DitherMode::default(),
            stems: StemMode::None,
            track: None,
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

/// Per-file levels after rate conversion, before quantization or lossy encoding.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderFileReport {
    pub path: String,
    pub format: AudioExportFormat,
    pub sample_rate: u32,
    /// Effective storage and quantization, present for WAV and FLAC.
    pub bit_depth: Option<BitDepth>,
    pub dither: Option<DitherMode>,
    /// FLAC only. Some players cannot decode clocks specified only in STREAMINFO.
    pub flac_streamable_subset: Option<bool>,
    /// Selected MP3 CBR or AAC long-term average target, excluding container overhead.
    pub target_bitrate_kbps: Option<f64>,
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
