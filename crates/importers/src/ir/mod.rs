//! Format-agnostic intermediate representation (IR) shared by all DAW project importers.

pub mod timing;

use std::collections::BTreeMap;
use std::path::PathBuf;

use oxitone_core::wire::TempoSync;
use oxitone_core::Beat;

/// Normalized representation of an imported DAW project before Oxitone mapping.
#[derive(Debug, Clone)]
pub struct ImportedProject {
    pub source_format: String,
    pub source_version: Option<String>,
    pub name: Option<String>,
    pub bpm: f64,
    pub time_signature: (u32, u32),
    pub sample_rate: u32,
    pub seed: u64,
    pub markers: Vec<ImportedMarker>,
    pub mixer_buses: Vec<ImportedMixerBus>,
    pub channels: Vec<ImportedChannel>,
    pub patterns: Vec<ImportedPattern>,
    pub tracks: Vec<ImportedTrack>,
    pub automation_lanes: Vec<ImportedAutomationLane>,
    /// Embedded sample bytes extracted from a container (e.g., FL zipped loop package), keyed by normalized filename/path.
    pub embedded_assets: BTreeMap<String, Vec<u8>>,
    /// Base directory of the source project file for resolving relative external sample paths.
    pub source_base_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct ImportedMarker {
    pub name: String,
    pub start_beat: Beat,
}

#[derive(Debug, Clone)]
pub struct ImportedMixerBus {
    /// Original mixer index (`0` = Master, `1..` = inserts).
    pub source_index: usize,
    pub name: Option<String>,
    pub level: f64,
    pub balance: f64,
    pub mute: bool,
    pub solo: bool,
    pub sends: Vec<ImportedSend>,
    pub fx_slots: Vec<ImportedEffectSlot>,
}

#[derive(Debug, Clone)]
pub struct ImportedSend {
    pub target_bus_index: usize,
    /// Linear send gain in `0..=1`. Ignored when `sidechain` is true (mapped to detector gain 1.0).
    pub ratio: f64,
    pub sidechain: bool,
    pub pre_fader: bool,
}

#[derive(Debug, Clone)]
pub struct ImportedEffectSlot {
    pub slot_index: usize,
    pub plugin_name: String,
    pub display_name: Option<String>,
    pub mix: f64,
    pub bypass: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportedChannelKind {
    Sampler,
    AudioClip,
    Synth,
    Automation,
    Layer,
}

#[derive(Debug, Clone)]
pub struct ImportedChannel {
    pub source_index: usize,
    pub name: String,
    pub kind: ImportedChannelKind,
    pub plugin_name: Option<String>,
    pub sample_path: Option<String>,
    pub root_key: u8,
    pub level: f64,
    pub pan: f64,
    pub mute: bool,
    pub mixer_bus_index: usize,
}

#[derive(Debug, Clone)]
pub struct ImportedNote {
    pub channel_index: usize,
    pub pitch: u8,
    pub start: Beat,
    pub duration: Beat,
    pub velocity: f64,
    pub off_velocity: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ImportedPattern {
    pub source_index: usize,
    pub name: Option<String>,
    pub length_beats: Beat,
    pub notes: Vec<ImportedNote>,
}

#[derive(Debug, Clone)]
pub struct ImportedTrack {
    pub source_index: usize,
    pub name: Option<String>,
    pub mute: bool,
    pub pattern_clips: Vec<ImportedPatternClip>,
    pub sample_clips: Vec<ImportedSampleClip>,
    pub automation_clips: Vec<ImportedAutomationClip>,
}

#[derive(Debug, Clone)]
pub struct ImportedPatternClip {
    pub pattern_source_index: usize,
    pub start_beat: Beat,
    pub duration_beats: Option<Beat>,
    pub source_offset_beats: Option<Beat>,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct ImportedSampleClip {
    pub channel_source_index: usize,
    pub start_beat: Beat,
    pub duration_beats: Option<Beat>,
    pub source_offset_beats: Option<Beat>,
    pub gain: f64,
    pub pan: f64,
    pub tempo_sync: TempoSync,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportedAutomationTarget {
    ProjectTempo,
    ChannelLevel(usize),
    ChannelPan(usize),
    ChannelMute(usize),
    MixerLevel(usize),
    MixerBalance(usize),
    MixerMute(usize),
    MixerSend {
        source_bus: usize,
        target_bus: usize,
    },
    Unresolved(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ImportedCurveMode {
    Step,
    Linear,
    Smooth,
    Tension(f64),
}

#[derive(Debug, Clone)]
pub struct ImportedAutomationPoint {
    pub beat: Beat,
    pub value: f64,
    pub mode: ImportedCurveMode,
}

#[derive(Debug, Clone)]
pub struct ImportedAutomationLane {
    pub source_channel_index: usize,
    pub name: String,
    pub target: ImportedAutomationTarget,
    pub points: Vec<ImportedAutomationPoint>,
    pub min_value: f64,
    pub max_value: f64,
}

#[derive(Debug, Clone)]
pub struct ImportedAutomationClip {
    pub automation_channel_index: usize,
    pub start_beat: Beat,
    pub duration_beats: Beat,
    pub source_offset_beats: Option<Beat>,
    pub enabled: bool,
}
