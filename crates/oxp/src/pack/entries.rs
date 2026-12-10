//! Entry assembly helpers for [`super::OxpBuilder`].

use std::collections::BTreeMap;

use oxitone_core::wire::{
    OxpAssetRef, OxpPluginSpec, OxpPresetEntry, OxpTargetArtifact, OxpUiSpec,
};
use oxitone_core::OxitoneError;

use crate::format::{oxp_err, sha256_hex, validate_entry_path, PackageEntry, SectionKind};
use crate::targets::is_valid_target_id;
use crate::typegen::generate_plugin_dts;

pub(super) struct TargetInput {
    pub target: String,
    pub filename: String,
    pub format: String,
    pub symbol: Option<String>,
    pub bytes: Vec<u8>,
}

pub(super) fn pack_targets(
    inputs: Vec<TargetInput>,
    entries: &mut Vec<PackageEntry>,
) -> Result<BTreeMap<String, OxpTargetArtifact>, OxitoneError> {
    let mut map = BTreeMap::new();
    for t in inputs {
        if !is_valid_target_id(&t.target) {
            return Err(oxp_err(format!("invalid OXP target id: {:?}", t.target)));
        }
        let entry_path = format!("binaries/{}/{}", t.target, t.filename);
        validate_entry_path(&entry_path)?;
        let sha256 = sha256_hex(&t.bytes);
        let art = OxpTargetArtifact {
            entry: entry_path.clone(),
            sha256,
            format: t.format,
            symbol: t.symbol.or_else(|| Some("oxitone_plugin_entry_v1".into())),
        };
        if map.insert(t.target.clone(), art).is_some() {
            return Err(oxp_err(format!("duplicate OXP target {:?}", t.target)));
        }
        entries.push(PackageEntry {
            path: entry_path,
            kind: SectionKind::Binary,
            executable: t.target != "wasm32-oxp",
            data: t.bytes,
        });
    }
    Ok(map)
}

pub(super) fn pack_ui(
    declarative_ui: Option<Vec<u8>>,
    entries: &mut Vec<PackageEntry>,
) -> Result<Option<OxpUiSpec>, OxitoneError> {
    let Some(ui_bytes) = declarative_ui else {
        return Ok(None);
    };
    let _: serde_json::Value = serde_json::from_slice(&ui_bytes)
        .map_err(|e| oxp_err(format!("declarative UI is not valid JSON: {e}")))?;
    let sha256 = sha256_hex(&ui_bytes);
    entries.push(PackageEntry {
        path: "ui/panel.json".into(),
        kind: SectionKind::Ui,
        executable: false,
        data: ui_bytes,
    });
    Ok(Some(OxpUiSpec {
        declarative: Some(OxpAssetRef {
            entry: "ui/panel.json".into(),
            sha256,
        }),
        native: None,
    }))
}

pub(super) fn pack_types(
    explicit: Option<String>,
    auto: bool,
    plugin: &OxpPluginSpec,
    entries: &mut Vec<PackageEntry>,
) -> Option<OxpAssetRef> {
    let src = explicit
        .or_else(|| auto.then(|| generate_plugin_dts(&plugin.manifest, &plugin.display_name)))?;
    let bytes = src.into_bytes();
    let sha256 = sha256_hex(&bytes);
    entries.push(PackageEntry {
        path: "types/index.d.ts".into(),
        kind: SectionKind::Types,
        executable: false,
        data: bytes,
    });
    Some(OxpAssetRef {
        entry: "types/index.d.ts".into(),
        sha256,
    })
}

pub(super) fn pack_presets(
    inputs: Vec<(String, String, Vec<u8>)>,
    entries: &mut Vec<PackageEntry>,
) -> Result<Option<Vec<OxpPresetEntry>>, OxitoneError> {
    if inputs.is_empty() {
        return Ok(None);
    }
    let mut list = Vec::with_capacity(inputs.len());
    for (id, name, bytes) in inputs {
        let _: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| oxp_err(format!("preset {id:?} is not valid JSON: {e}")))?;
        let path = format!("presets/{id}.json");
        validate_entry_path(&path)?;
        let sha256 = sha256_hex(&bytes);
        entries.push(PackageEntry {
            path: path.clone(),
            kind: SectionKind::Preset,
            executable: false,
            data: bytes,
        });
        list.push(OxpPresetEntry {
            id,
            name,
            entry: path,
            sha256,
        });
    }
    Ok(Some(list))
}
