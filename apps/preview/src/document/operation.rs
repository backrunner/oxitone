//! Versioned editing requests. Source models and service events live in wire.rs.
use super::wire::AutomationRangeEdit;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DocumentOperation {
    SampleDrop {
        drop: crate::browser::sample_drop::SampleDrop,
    },
    BounceTrack {
        track: usize,
    },
    Vst3 {
        command: crate::vst3::model::Command,
    },
    Generator {
        command: crate::generator::wire::GeneratorCommand,
    },
    AutomateParameter {
        edit: crate::mixer::automation::ParameterAutomation,
    },
    AssignPlugin {
        plugin: String,
        owner: String,
        target: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
    },
    Project {
        edit: crate::document::project_edit::ProjectEdit,
    },
    Arrangement {
        edit: crate::playlist::edit::ArrangementEdit,
    },
    EffectOrder {
        site: String,
        owner: String,
        order: Vec<String>,
    },
    PlanMaterializeRack {
        site: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        owner: Option<String>,
    },
    Configuration {
        site: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        usage: Option<String>,
        edit: crate::document::configuration::wire::ConfigurationEdit,
    },
    AutomationRange {
        site: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        lane: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        clip: Option<String>,
        edit: AutomationRangeEdit,
    },
    Notes {
        site: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        placement: Option<String>,
        edits: Vec<Value>,
    },
    PlanMaterialize {
        site: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        placement: Option<String>,
        edits: Vec<Value>,
    },
    ConfirmMaterialize {
        plan_id: String,
    },
    CancelMaterialize {
        plan_id: String,
    },
    ResolveConflict {
        file_name: String,
        disk_hash: String,
        resolution: String,
    },
    Code {
        file_name: String,
        text: String,
    },
    CreateFile {
        file_name: String,
        text: String,
    },
    RenameFile {
        file_name: String,
        next_file_name: String,
    },
    DeleteFile {
        file_name: String,
    },
    CreateDirectory {
        path: String,
    },
    Undo,
    Redo,
    Save,
    SaveCopy {
        path: String,
    },
    Query,
    RefreshPlugins,
    VerifyPlugin {
        plugin: String,
    },
    InstallPlugin {
        package_name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
    UpgradePlugin {
        package_name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
    UninstallPlugin {
        package_name: String,
    },
    RepairPlugin {
        package_name: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRequest {
    pub document_protocol_version: String,
    pub session_id: String,
    pub request_id: String,
    pub base_revision: u64,
    pub operation: DocumentOperation,
}
