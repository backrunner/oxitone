//! Project snapshot wire type and its canonical decode/encode entry points.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::authoring::{
    AutomationClipSpec, AutomationLaneSpec, ChannelSpec, MixerChannelSpec, PatternClipSpec,
    PatternSpec, SampleClipSpec,
};
use super::basic::{MarkerSpec, TempoSegment, TimeSignatureSegment, TrackSpec};
use super::serde_util::u64_string;
use super::{EntityId, SampleRef};
use crate::canonical::to_canonical_json;
use crate::error::{codes, OxitoneError};
use crate::version::check_protocol_version;

/// Immutable, fully validated project state exchanged with the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSnapshot {
    pub protocol_version: String,
    #[serde(with = "u64_string")]
    pub revision: u64,
    pub id: EntityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub sample_rate: u32,
    pub block_size: u32,
    pub seed: u64,
    pub tempo_map: Vec<TempoSegment>,
    pub time_signature_map: Vec<TimeSignatureSegment>,
    pub markers: Vec<MarkerSpec>,
    pub tracks: Vec<TrackSpec>,
    pub patterns: Vec<PatternSpec>,
    pub pattern_clips: Vec<PatternClipSpec>,
    pub sample_clips: Vec<SampleClipSpec>,
    pub samples: Vec<SampleRef>,
    pub channels: Vec<ChannelSpec>,
    pub mixer_channels: Vec<MixerChannelSpec>,
    pub automation: Vec<AutomationLaneSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation_clips: Option<Vec<AutomationClipSpec>>,
}

/// Decode a project JSON document. Unknown fields are ignored; an unknown
/// major version (or newer minor) returns `ProtocolVersionUnsupported`.
pub fn decode_project_snapshot(json: &str) -> Result<ProjectSnapshot, OxitoneError> {
    let value: Value = serde_json::from_str(json)
        .map_err(|e| OxitoneError::new(codes::INVALID_PROJECT, format!("invalid JSON: {e}")))?;
    let version = value
        .get("protocolVersion")
        .and_then(Value::as_str)
        .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "missing protocolVersion"))?;
    check_protocol_version(version)?;
    let snapshot = serde_json::from_value(value)
        .map_err(|e| OxitoneError::new(codes::INVALID_PROJECT, format!("invalid snapshot: {e}")))?;
    check_snapshot_version(&snapshot)?;
    Ok(snapshot)
}

/// Check both the version and feature floor, including in-memory snapshot callers.
pub fn check_snapshot_version(snapshot: &ProjectSnapshot) -> Result<(), OxitoneError> {
    check_protocol_version(&snapshot.protocol_version)?;
    let minor = snapshot
        .protocol_version
        .split_once('.')
        .unwrap()
        .1
        .parse::<u64>()
        .unwrap();
    if minor < 7 && snapshot.channels.iter().any(|c| c.midi_routes.is_some()) {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "MIDI routes require protocol 1.7",
        ));
    }
    if minor < 6
        && snapshot
            .mixer_channels
            .iter()
            .any(|bus| bus.insert_routes.is_some())
    {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "insert bus routes require protocol 1.6",
        ));
    }
    if minor < 5
        && snapshot
            .automation
            .iter()
            .any(|lane| lane.priority.is_some())
    {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "automation priority requires protocol 1.5",
        ));
    }
    if minor < 4 && snapshot.channels.iter().any(|c| c.output_routes.is_some()) {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "instrument output routes require protocol 1.4",
        ));
    }
    if minor < 3
        && (snapshot.channels.iter().any(|c| {
            c.instrument.plugin_id.starts_with("vst3.")
                || c.effect_chain
                    .iter()
                    .any(|e| e.state.is_some() || e.plugin_id.starts_with("vst3."))
        }) || snapshot.mixer_channels.iter().any(|b| {
            b.inserts
                .iter()
                .any(|e| e.state.is_some() || e.plugin_id.starts_with("vst3."))
        }))
    {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "VST3 project plugins and effect state require protocol 1.3",
        ));
    }
    if minor < 2
        && (snapshot.patterns.iter().any(|p| p.parts.is_some())
            || snapshot
                .tracks
                .iter()
                .any(|t| t.mute.is_some() || t.solo.is_some())
            || snapshot.automation_clips.is_some()
            || snapshot
                .automation
                .iter()
                .any(|lane| lane.playback.is_some()))
    {
        return Err(OxitoneError::with_path(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "Pattern parts, Track mute/solo and Playlist automation require protocol 1.2",
            "$.protocolVersion",
        ));
    }
    let has_instances = snapshot.channels.iter().any(|channel| {
        channel.instrument.instance_id.is_some()
            || channel
                .effect_chain
                .iter()
                .any(|effect| effect.instance_id.is_some())
    }) || snapshot.mixer_channels.iter().any(|bus| {
        bus.inserts
            .iter()
            .any(|effect| effect.instance_id.is_some())
    });
    if minor < 1
        && (has_instances
            || snapshot
                .automation
                .iter()
                .any(|lane| lane.target.scope.is_some()))
    {
        return Err(OxitoneError::with_path(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "plugin instances and scoped automation require engine protocol 1.1",
            "$.protocolVersion",
        ));
    }
    Ok(())
}

/// Serialize a snapshot as canonical JSON (with trailing LF).
pub fn encode_project_snapshot(snapshot: &ProjectSnapshot) -> Result<String, OxitoneError> {
    check_snapshot_version(snapshot)?;
    to_canonical_json(snapshot)
}
