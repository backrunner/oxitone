//! Source sample identity, format and non-destructive edits (04-api-contracts.md).

use serde::{Deserialize, Serialize};

use super::serde_util::{opt_u64_string, u64_string};
use super::EntityId;
use crate::beat::Beat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FadeCurve {
    Linear,
    EqualPower,
    Exponential,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FadeSpec {
    #[serde(with = "u64_string")]
    pub length_frames: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<FadeCurve>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizeSpec {
    pub peak_db: f64,
}

/// Non-destructive sample edit descriptor (baked at prepare, not automatable).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleEditSpec {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_u64_string"
    )]
    pub start_frame: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_u64_string"
    )]
    pub end_frame: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_dc: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declip: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalize: Option<NormalizeSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<FadeSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<FadeSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossfade: Option<FadeSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SampleFormat {
    Wav,
    Aiff,
    Flac,
    Mp3,
    Mp4,
    M4a,
    Aac,
    Ogg,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleRef {
    pub id: EntityId,
    pub asset_uri: String,
    pub sha256: String,
    pub format: SampleFormat,
    pub sample_rate: u32,
    pub channels: u8,
    #[serde(with = "u64_string")]
    pub frames: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<SampleEditSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub musical_length_beats: Option<Beat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<super::SampleProvenance>,
}
