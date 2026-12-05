//! Serde wire types for optional MCP and module generators under Document Protocol 2.0.
use crate::document::wire::{DocumentError, SourceNote};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorField {
    pub id: String,
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_toggle: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorAction {
    pub id: String,
    pub title: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepts_selection: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepts_reference_audio: Option<bool>,
    pub fields: Vec<GeneratorField>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorCatalogEntry {
    pub handle: String,
    pub generator_id: String,
    pub version: String,
    pub display_name: String,
    pub vendor: String,
    pub scope: String,
    pub transport_kind: String,
    pub endpoint_label: String,
    pub status: String,
    #[serde(default)]
    pub diagnostic: Option<String>,
    pub actions: Vec<GeneratorAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorClipRef {
    pub sample: usize,
    pub clip: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorJobView {
    pub id: String,
    #[allow(dead_code)]
    pub generator: String,
    pub generator_name: String,
    pub action_id: String,
    #[allow(dead_code)]
    pub action_kind: String,
    pub status: String,
    #[serde(default)]
    pub progress: Option<String>,
    #[serde(default)]
    pub track: Option<usize>,
    pub start_beat: f64,
    pub duration_beats: f64,
    #[serde(default)]
    pub error: Option<DocumentError>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GeneratorStemFile {
    pub name: String,
    #[allow(dead_code)]
    pub path: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GeneratorArtifact {
    AudioTake {
        id: String,
        #[allow(dead_code)]
        job_id: String,
        generator_name: String,
        label: String,
        path: String,
        start_beat: f64,
        duration_beats: f64,
        #[serde(default)]
        track: Option<usize>,
    },
    AudioStems {
        id: String,
        #[allow(dead_code)]
        job_id: String,
        generator_name: String,
        label: String,
        stems: Vec<GeneratorStemFile>,
        start_beat: f64,
        duration_beats: f64,
        #[serde(default)]
        #[allow(dead_code)]
        source_clip: Option<GeneratorClipRef>,
    },
    Pattern {
        id: String,
        #[allow(dead_code)]
        job_id: String,
        generator_name: String,
        label: String,
        length_beats: f64,
        notes: Vec<SourceNote>,
        start_beat: f64,
        duration_beats: f64,
        #[serde(default)]
        track: Option<usize>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpPollingSpec {
    pub status_tool: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id_field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_arg_field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum McpTransportSpec {
    Http {
        url: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        bearer_token_env: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        headers: Option<BTreeMap<String, String>>,
    },
    Stdio {
        command: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        args: Option<Vec<String>>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerRegistration {
    pub generator_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    pub transport: McpTransportSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub polling: Option<McpPollingSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<GeneratorAction>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GeneratorCommand {
    Refresh,
    Inspect {
        generator: String,
    },
    AddMcp {
        server: McpServerRegistration,
    },
    RemoveMcp {
        generator: String,
    },
    Run {
        generator: String,
        action_id: String,
        values: BTreeMap<String, Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        track: Option<usize>,
        start_beat: f64,
        duration_beats: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        reference_audio: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        source_clip: Option<GeneratorClipRef>,
    },
    Cancel {
        job_id: String,
    },
    Commit {
        artifact_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        track: Option<usize>,
        start_beat: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_beats: Option<f64>,
        fit_mode: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        mute_source_clip: Option<bool>,
    },
    Discard {
        artifact_id: String,
    },
}
