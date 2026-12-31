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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_host_version_exclusive: Option<String>,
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

impl PluginManifest {
    /// Validate release metadata independently of the machine doing the packing.
    pub fn host_interval(
        &self,
    ) -> Result<(semver::Version, Option<semver::Version>), crate::OxitoneError> {
        let invalid = |field: &str| {
            crate::OxitoneError::new(
                crate::codes::PLUGIN_MANIFEST_MISMATCH,
                format!("invalid {field} for {}", self.plugin_id),
            )
        };
        let parse = |text: &str, field: &str| {
            let v = semver::Version::parse(text).map_err(|_| invalid(field))?;
            if text.len() > 128 || v.major.max(v.minor).max(v.patch) > 9_007_199_254_740_991 {
                return Err(invalid(field));
            }
            Ok(v)
        };
        parse(&self.plugin_version, "pluginVersion")?;
        let min = parse(&self.min_host_version, "minHostVersion")?;
        let max = self
            .max_host_version_exclusive
            .as_deref()
            .map(|s| parse(s, "maxHostVersionExclusive"))
            .transpose()?;
        if max
            .as_ref()
            .is_some_and(|upper| !min.cmp_precedence(upper).is_lt())
        {
            return Err(invalid("host version interval"));
        }
        Ok((min, max))
    }

    /// Check the running host release before resolving a dependency or loading code.
    pub fn check_host_version(&self) -> Result<(), crate::OxitoneError> {
        let (min, max) = self.host_interval()?;
        let host = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("crate semver");
        if host.cmp_precedence(&min).is_lt()
            || max
                .as_ref()
                .is_some_and(|upper| !host.cmp_precedence(upper).is_lt())
        {
            return Err(crate::OxitoneError::new(
                crate::codes::PLUGIN_ABI_MISMATCH,
                format!(
                    "{}@{} requires Oxitone >={min}{} (current {host})",
                    self.plugin_id,
                    self.plugin_version,
                    max.map(|v| format!(" <{v}")).unwrap_or_default()
                ),
            ));
        }
        Ok(())
    }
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
