//! Explicit plugin registration (ABI 1.0), mirrored by packages/protocol/src/plugins/plugin.ts.
use super::ParameterSpec;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginResourceSlotSpec {
    pub id: String,
    pub kind: String,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginManifest {
    pub plugin_id: String,
    pub plugin_version: String,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub min_host_version: String,
    pub kind: String,
    pub input_layout: String,
    pub output_layout: String,
    pub parameters: Vec<ParameterSpec>,
    pub sidechain_input: bool,
    pub reports_tail: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_state: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_resources: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_migrate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_resources: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_passthrough: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_tap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_only_params: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport_aware: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi_input: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi_output: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefer_isolation: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_params_in_create: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_schema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resources: Option<Vec<PluginResourceSlotSpec>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_polyphony: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegisterPluginOptions {
    pub library_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_hash: Option<String>,
    pub manifest: PluginManifest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredPlugin {
    pub plugin_id: String,
    pub plugin_version: String,
    pub sha256: String,
}
