//! OXP 1.0 standalone plugin package manifest and registration wire types.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::PluginManifest;

pub const OXP_MANIFEST_VERSION: u32 = 1;

/// Package physical layout reported by OXP inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OxpPackageFormat {
    Solid,
    Bundle,
}

/// Target binary artifact declared inside an `.oxp` package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OxpTargetArtifact {
    pub entry: String,
    pub sha256: String,
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}

/// Integrity-pinned asset entry inside an `.oxp` package (UI, types, signature).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OxpAssetRef {
    pub entry: String,
    pub sha256: String,
}

/// Declarative or native UI entries bundled inside an `.oxp` package.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OxpUiSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declarative: Option<OxpAssetRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<BTreeMap<String, OxpAssetRef>>,
}

/// Factory preset bundled inside an `.oxp` package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OxpPresetEntry {
    pub id: String,
    pub name: String,
    pub entry: String,
    pub sha256: String,
}

/// Authoring metadata paired with the ABI 1.0 plugin manifest inside `oxp.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OxpPluginSpec {
    pub display_name: String,
    pub vendor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(flatten)]
    pub manifest: PluginManifest,
}

/// Root `oxp.json` manifest (one plugin per `.oxp`, isomorphic for solid & bundle).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OxpManifest {
    pub oxp_version: u32,
    pub plugin: OxpPluginSpec,
    pub targets: BTreeMap<String, OxpTargetArtifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<OxpUiSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<OxpAssetRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presets: Option<Vec<OxpPresetEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deterministic: Option<String>,
}

/// Options to load and register a standalone `.oxp` package (solid file or bundle dir).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegisterOxpOptions {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_oxp_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_binary_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// Registration report returned after verifying and loading an `.oxp` package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredOxp {
    pub plugin_id: String,
    pub plugin_version: String,
    pub display_name: String,
    pub vendor: String,
    pub format: OxpPackageFormat,
    pub target: String,
    pub oxp_sha256: String,
    pub binary_sha256: String,
    pub resolved_library_path: String,
}
