//! Audio render/export wire options and reports
//! (`04-api-contracts.md` §RenderOptions/RenderReport, `06-format-and-export.md`).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use super::serde_util::u64_string;
use super::EntityId;
use crate::beat::Beat;

/// Wall-clock seconds or integer sample frames (authoritative on the DSP
/// timeline). Frames serialize as decimal strings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged, rename_all = "camelCase")]
pub enum Timecode {
    Seconds {
        seconds: f64,
    },
    Frames {
        #[serde(with = "u64_string")]
        frames: u64,
    },
}

/// Render range boundary: exactly one of bar / beat / timecode / marker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, rename_all = "camelCase")]
pub enum RenderPosition {
    Bar { bar: u32 },
    Beat { beat: Beat },
    Timecode(Timecode),
    Marker { marker: EntityId },
}

/// PCM / float bit depth for WAV & FLAC export (`"float32"` on the wire).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BitDepth {
    Pcm16,
    Pcm24,
    #[default]
    Float32,
}

impl BitDepth {
    /// Storage width of one channel sample in an uncompressed WAV.
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 => 4,
        }
    }
}

impl Serialize for BitDepth {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            BitDepth::Pcm16 => serializer.serialize_u8(16),
            BitDepth::Pcm24 => serializer.serialize_u8(24),
            BitDepth::Float32 => serializer.serialize_str("float32"),
        }
    }
}

impl<'de> Deserialize<'de> for BitDepth {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value.as_u64() {
            Some(16) => return Ok(BitDepth::Pcm16),
            Some(24) => return Ok(BitDepth::Pcm24),
            _ => {}
        }
        if value.as_str() == Some("float32") {
            return Ok(BitDepth::Float32);
        }
        Err(serde::de::Error::custom(
            "bitDepth must be 16, 24, or \"float32\"",
        ))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Dither {
    #[default]
    Tpdf,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StemMode {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "mixer-channels")]
    MixerChannels,
    #[serde(rename = "tracks")]
    Tracks,
}

/// Where a single-track mixdown takes its signal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackTap {
    /// After the track's channel inserts, fader and pan, ahead of every bus. Play the file on the
    /// same bus and it sounds like the track did.
    #[default]
    #[serde(rename = "mixer-input")]
    MixerInput,
    /// Through buses, sends, the master chain and the limiter.
    #[serde(rename = "master")]
    Master,
}

/// Render one track alone into a single file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrackMixdown {
    pub id: EntityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tap: Option<TrackTap>,
}

/// Supported offline audio export container/codec formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioExportFormat {
    Wav,
    Flac,
    Mp3,
    Ogg,
    M4a,
    Aac,
}

/// Windowed-sinc tier. Realtime and offline playback default to 256 taps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ResampleQuality {
    #[serde(rename = "64-sinc")]
    Sinc64,
    #[default]
    #[serde(rename = "256-sinc")]
    Sinc256,
    #[serde(rename = "512-sinc")]
    Sinc512,
}

/// Per-format export target in a multi-format single-pass render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderFormatTarget {
    pub format: AudioExportFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_depth: Option<BitDepth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dither: Option<Dither>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate_kbps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression_level: Option<u8>,
}

/// Collision handling for a single audio file or a complete stem directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputPolicy {
    #[default]
    Replace,
    Number,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderOptions {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_exists: Option<OutputPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<RenderPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<RenderPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respect_solo: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_depth: Option<BitDepth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dither: Option<Dither>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stems: Option<StemMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<TrackMixdown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_metronome: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<AudioExportFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formats: Option<Vec<RenderFormatTarget>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate_kbps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression_level: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resample_quality: Option<ResampleQuality>,
    /// Base directory for resolving relative `SampleRef.assetUri` values
    /// during the render (absolute URIs are used as-is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_base_dir: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderFileReport {
    pub path: String,
    pub format: AudioExportFormat,
    pub sample_rate: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_depth: Option<BitDepth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dither: Option<Dither>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flac_streamable_subset: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_bitrate_kbps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stem: Option<EntityId>,
    pub duration_seconds: f64,
    pub peak_dbfs: f64,
    pub true_peak_dbfs: f64,
    pub integrated_lufs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderReport {
    pub files: Vec<RenderFileReport>,
    #[serde(with = "u64_string")]
    pub graph_latency_frames: u64,
}
