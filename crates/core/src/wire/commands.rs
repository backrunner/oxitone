//! Command/event envelopes and engine/render option wire types
//! (04-api-contracts.md §Facade 与 commands, §Wire messages).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::serde_util::{opt_u64_string, u64_string};
use super::snapshot::ProjectSnapshot;
use super::EntityId;
use crate::beat::Beat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransportCommandKind {
    Play,
    Pause,
    Stop,
    Seek,
}

/// Versioned command envelope sent from TypeScript to the native engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NativeCommand {
    Compile {
        #[serde(with = "u64_string")]
        revision: u64,
        snapshot: Box<ProjectSnapshot>,
    },
    Transport {
        command: TransportCommandKind,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "opt_u64_string"
        )]
        frame: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        beat: Option<Beat>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seconds: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        loop_region: Option<LoopRegion>,
    },
    SetParameter {
        entity_id: EntityId,
        parameter_id: String,
        value: f64,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "opt_u64_string"
        )]
        at_frame: Option<u64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopRegion {
    #[serde(with = "u64_string")]
    pub start_frame: u64,
    #[serde(with = "u64_string")]
    pub end_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NativeEventType {
    Compiled,
    Transport,
    Meter,
    Diagnostic,
    Fault,
}

/// Event envelope emitted by the native engine to TypeScript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeEvent {
    pub protocol_version: String,
    #[serde(with = "u64_string")]
    pub revision: u64,
    #[serde(rename = "type")]
    pub event_type: NativeEventType,
    pub payload: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LatencyMode {
    Buffered,
    Direct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AllowPlugins {
    #[serde(rename = "signed-only", alias = "signedOnly")]
    SignedOnly,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceRatePolicy {
    #[serde(rename = "adapt-device", alias = "adaptDevice")]
    AdaptDevice,
    Resample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceChangePolicy {
    #[serde(rename = "follow-default", alias = "followDefault")]
    FollowDefault,
    Pause,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetronomeOptions {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
}

/// Explicit headless processing uses the real renderer and a simulated sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioBackend {
    Device,
    Simulated,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_ahead_blocks: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_mode: Option<LatencyMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_plugins: Option<AllowPlugins>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_backend: Option<AudioBackend>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_rate_policy: Option<DeviceRatePolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_change_policy: Option<DeviceChangePolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metronome: Option<MetronomeOptions>,
    /// Load embedded first-party plugins by default (`true`); set `false` for pure external `.oxp` engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_builtins: Option<bool>,
}
