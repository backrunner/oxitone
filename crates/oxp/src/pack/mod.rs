//! Dedicated Rust Packaging SDK (`OxpBuilder`) for emitting verified single-plugin
//! `.oxp` packages as either solid `OXP1` binaries or unpacked directory bundles.

mod entries;

use std::fs;
use std::path::{Path, PathBuf};

use oxitone_core::wire::{OxpManifest, OxpPackageFormat, OxpPluginSpec, OXP_MANIFEST_VERSION};
use oxitone_core::{codes, OxitoneError};

use crate::bundle::write_bundle;
use crate::format::{
    oxp_err, validate_entry_path, validate_manifest, PackageEntry, SectionKind, SolidWriteOptions,
};
use crate::solid::write_solid;
use crate::targets::{default_binary_filename, default_binary_format};
use entries::{pack_presets, pack_targets, pack_types, pack_ui, TargetInput};

/// Output container choice for [`OxpBuilder::write`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OxpPackFormat {
    Solid(SolidWriteOptions),
    Bundle,
}

/// Summary returned after packing a verified `.oxp` artifact.
#[derive(Debug, Clone)]
pub struct PackResult {
    pub output_path: PathBuf,
    pub format: OxpPackageFormat,
    pub oxp_sha256: String,
    pub manifest: OxpManifest,
    pub entry_count: usize,
}

/// Fluent builder for packing one plugin into a standalone `.oxp` solid file or bundle.
pub struct OxpBuilder {
    plugin: OxpPluginSpec,
    targets: Vec<TargetInput>,
    declarative_ui: Option<Vec<u8>>,
    types_dts: Option<String>,
    auto_types: bool,
    presets: Vec<(String, String, Vec<u8>)>,
    resources: Vec<(String, Vec<u8>)>,
    deterministic: Option<String>,
}

impl OxpBuilder {
    pub fn new(plugin: OxpPluginSpec) -> Self {
        Self {
            plugin,
            targets: Vec::new(),
            declarative_ui: None,
            types_dts: None,
            auto_types: true,
            presets: Vec::new(),
            resources: Vec::new(),
            deterministic: Some("bitwise".into()),
        }
    }

    pub fn add_target_bytes(
        mut self,
        target: impl Into<String>,
        filename: Option<String>,
        bytes: Vec<u8>,
        format: Option<String>,
        symbol: Option<String>,
    ) -> Self {
        let target = target.into();
        let filename = filename
            .unwrap_or_else(|| default_binary_filename(&self.plugin.manifest.plugin_id, &target));
        let format = format.unwrap_or_else(|| default_binary_format(&target).to_owned());
        self.targets.push(TargetInput {
            target,
            filename,
            format,
            symbol,
            bytes,
        });
        self
    }

    pub fn add_target_file(
        self,
        target: impl Into<String>,
        file_path: &Path,
        format: Option<String>,
        symbol: Option<String>,
    ) -> Result<Self, OxitoneError> {
        let bytes = fs::read(file_path)
            .map_err(|e| OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string()))?;
        let filename = file_path
            .file_name()
            .and_then(|s| s.to_str())
            .map(ToOwned::to_owned);
        Ok(self.add_target_bytes(target, filename, bytes, format, symbol))
    }

    pub fn with_declarative_ui_bytes(mut self, json_bytes: Vec<u8>) -> Self {
        self.declarative_ui = Some(json_bytes);
        self
    }

    pub fn with_declarative_ui_value(
        mut self,
        value: &serde_json::Value,
    ) -> Result<Self, OxitoneError> {
        self.declarative_ui = Some(
            serde_json::to_vec_pretty(value)
                .map_err(|e| oxp_err(format!("cannot serialize declarative UI: {e}")))?,
        );
        Ok(self)
    }

    pub fn with_types(mut self, dts_source: impl Into<String>) -> Self {
        self.types_dts = Some(dts_source.into());
        self.auto_types = false;
        self
    }

    pub fn without_types(mut self) -> Self {
        self.types_dts = None;
        self.auto_types = false;
        self
    }

    pub fn add_preset(
        mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        json_bytes: Vec<u8>,
    ) -> Self {
        self.presets.push((id.into(), name.into(), json_bytes));
        self
    }

    pub fn add_resource(mut self, rel_path: impl Into<String>, bytes: Vec<u8>) -> Self {
        self.resources.push((rel_path.into(), bytes));
        self
    }

    pub fn deterministic(mut self, mode: Option<String>) -> Self {
        self.deterministic = mode;
        self
    }

    pub fn write(
        self,
        output_path: &Path,
        format: OxpPackFormat,
    ) -> Result<PackResult, OxitoneError> {
        if self.targets.is_empty() {
            return Err(oxp_err("OxpBuilder requires at least one target binary"));
        }
        let mut entries: Vec<PackageEntry> = Vec::new();
        let targets = pack_targets(self.targets, &mut entries)?;
        let ui = pack_ui(self.declarative_ui, &mut entries)?;
        let types = pack_types(self.types_dts, self.auto_types, &self.plugin, &mut entries);
        let presets = pack_presets(self.presets, &mut entries)?;
        for (rel, data) in self.resources {
            validate_entry_path(&rel)?;
            entries.push(PackageEntry {
                path: rel,
                kind: SectionKind::Resource,
                executable: false,
                data,
            });
        }
        let manifest = OxpManifest {
            oxp_version: OXP_MANIFEST_VERSION,
            plugin: self.plugin,
            targets,
            ui,
            types,
            presets,
            deterministic: self.deterministic,
        };
        validate_manifest(&manifest)?;
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| oxp_err(format!("failed to serialize oxp.json: {e}")))?;
        entries.push(PackageEntry {
            path: "oxp.json".into(),
            kind: SectionKind::Manifest,
            executable: false,
            data: manifest_bytes,
        });
        let entry_count = entries.len();
        let (pkg_format, oxp_sha256) = match format {
            OxpPackFormat::Solid(opts) => (
                OxpPackageFormat::Solid,
                write_solid(output_path, entries, opts)?,
            ),
            OxpPackFormat::Bundle => (
                OxpPackageFormat::Bundle,
                write_bundle(output_path, entries)?,
            ),
        };
        Ok(PackResult {
            output_path: output_path.to_path_buf(),
            format: pkg_format,
            oxp_sha256,
            manifest,
            entry_count,
        })
    }
}
