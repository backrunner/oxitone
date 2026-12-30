//! Typed document operations; these never mutate the native render graph directly.
use serde::{Deserialize, Deserializer, Serialize};

fn deserialize_nullable_opt<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MixValues {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pan: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solo: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TempoSegmentEdit {
    pub start_beat: f64,
    pub bpm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSignatureEdit {
    pub start_bar: u32,
    pub numerator: u32,
    pub denominator: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkerEdit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub start_beat: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProjectEdit {
    EffectOrder {
        owner: String,
        index: usize,
        order: Vec<usize>,
    },
    Channel {
        index: usize,
        values: MixValues,
    },
    Bus {
        index: usize,
        values: MixValues,
    },
    Track {
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        enabled: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mute: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        solo: Option<bool>,
    },
    Tempo {
        bpm: f64,
    },
    Instrument {
        index: usize,
        config: serde_json::Value,
    },
    Effect {
        owner: String,
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        config: Option<serde_json::Value>,
    },
    CreatePattern {
        length_beats: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place_on_new_track: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    CreateTrack {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channels: Option<Vec<usize>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tempo: Option<f64>,
    },
    RenameTrack {
        index: usize,
        name: Option<String>,
    },
    RemoveTrack {
        index: usize,
    },
    TrackChannels {
        index: usize,
        channels: Vec<usize>,
    },
    TrackTempo {
        index: usize,
        bpm: Option<f64>,
    },
    CreateChannel {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mixer_channel_index: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instrument: Option<serde_json::Value>,
    },
    RenameChannel {
        index: usize,
        name: Option<String>,
    },
    RemoveChannel {
        index: usize,
    },
    ChannelRoute {
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mixer_channel_index: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        swing: Option<f64>,
    },
    CreateBus {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    RenameBus {
        index: usize,
        name: Option<String>,
    },
    RemoveBus {
        index: usize,
    },
    BusSend {
        index: usize,
        destination_index: usize,
        ratio: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pre_fader: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sidechain: Option<bool>,
    },
    RemoveBusSend {
        index: usize,
        destination_index: usize,
    },
    BusMasterSend {
        index: usize,
        ratio: f64,
    },
    TempoMap {
        segments: Vec<TempoSegmentEdit>,
    },
    TimeSignatureMap {
        segments: Vec<TimeSignatureEdit>,
    },
    Markers {
        markers: Vec<MarkerEdit>,
    },
    PatternClip {
        clip: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transpose: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        velocity_scale: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probability: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_seed: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_offset_beats: Option<f64>,
        #[serde(
            default,
            deserialize_with = "deserialize_nullable_opt",
            skip_serializing_if = "Option::is_none"
        )]
        loop_count: Option<Option<u32>>,
        #[serde(
            default,
            deserialize_with = "deserialize_nullable_opt",
            skip_serializing_if = "Option::is_none"
        )]
        last_beat: Option<Option<f64>>,
    },
    SampleClip {
        clip: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gain: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pan: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rate: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tempo_sync: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_offset_beats: Option<f64>,
    },
}
