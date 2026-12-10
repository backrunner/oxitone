//! Semantic validation of OXP 1.0 `oxp.json` manifests.

use oxitone_core::wire::{OxpManifest, OXP_MANIFEST_VERSION};
use oxitone_core::{codes, OxitoneError};
use oxitone_plugin::abi::ABI_MAJOR;

use crate::format::{is_valid_plugin_id, is_valid_sha256_hex, oxp_err, validate_entry_path};
use crate::targets::is_valid_target_id;

pub fn validate_manifest(manifest: &OxpManifest) -> Result<(), OxitoneError> {
    if manifest.oxp_version != OXP_MANIFEST_VERSION {
        return Err(OxitoneError::new(
            codes::PLUGIN_ABI_MISMATCH,
            format!("unsupported oxpVersion {}", manifest.oxp_version),
        ));
    }
    if manifest.plugin.display_name.trim().is_empty() || manifest.plugin.vendor.trim().is_empty() {
        return Err(oxp_err("plugin displayName and vendor must be non-empty"));
    }
    let pm = &manifest.plugin.manifest;
    if pm.abi_major != ABI_MAJOR {
        return Err(OxitoneError::new(
            codes::PLUGIN_ABI_MISMATCH,
            format!("unsupported plugin abiMajor {}", pm.abi_major),
        ));
    }
    if !is_valid_plugin_id(&pm.plugin_id) {
        return Err(oxp_err(format!("invalid pluginId {:?}", pm.plugin_id)));
    }
    if pm.parameters.len() > oxitone_plugin::abi::OXI_MAX_PARAMS {
        return Err(oxp_err("plugin parameter count exceeds ABI 1.0 budget"));
    }
    semver::Version::parse(&pm.plugin_version)
        .map_err(|_| oxp_err("invalid pluginVersion semver"))?;
    semver::Version::parse(&pm.min_host_version)
        .map_err(|_| oxp_err("invalid minHostVersion semver"))?;
    if manifest.targets.is_empty() || manifest.targets.len() > 32 {
        return Err(oxp_err(
            "OXP manifest must declare between 1 and 32 targets",
        ));
    }
    if let Some(det) = &manifest.deterministic {
        if !matches!(det.as_str(), "bitwise" | "bounded" | "non-deterministic") {
            return Err(oxp_err(format!("invalid deterministic mode {det:?}")));
        }
    }
    for (target, art) in &manifest.targets {
        if !is_valid_target_id(target) {
            return Err(oxp_err(format!("unsupported OXP target id: {target:?}")));
        }
        if !matches!(art.format.as_str(), "cdylib" | "wasm") {
            return Err(oxp_err(format!(
                "unsupported OXP target format: {:?}",
                art.format
            )));
        }
        if let Some(sym) = &art.symbol {
            if sym.is_empty() || sym.len() > 128 {
                return Err(oxp_err(format!("invalid symbol for target {target:?}")));
            }
        }
        validate_entry_path(&art.entry)?;
        if !is_valid_sha256_hex(&art.sha256) {
            return Err(oxp_err(format!("invalid sha256 for target {target:?}")));
        }
    }
    if let Some(ui) = &manifest.ui {
        if let Some(decl) = &ui.declarative {
            validate_entry_path(&decl.entry)?;
            if !is_valid_sha256_hex(&decl.sha256) {
                return Err(oxp_err("invalid sha256 for declarative UI"));
            }
        }
        if let Some(native) = &ui.native {
            for (target, asset) in native {
                if !is_valid_target_id(target) {
                    return Err(oxp_err(format!("invalid native UI target: {target:?}")));
                }
                validate_entry_path(&asset.entry)?;
                if !is_valid_sha256_hex(&asset.sha256) {
                    return Err(oxp_err(format!("invalid native UI sha256 for {target:?}")));
                }
            }
        }
    }
    if let Some(types) = &manifest.types {
        validate_entry_path(&types.entry)?;
        if !is_valid_sha256_hex(&types.sha256) {
            return Err(oxp_err("invalid sha256 for types declaration"));
        }
    }
    if let Some(presets) = &manifest.presets {
        if presets.len() > 256 {
            return Err(oxp_err("OXP manifest exceeds 256 presets"));
        }
        for preset in presets {
            if preset.id.is_empty() || preset.name.is_empty() {
                return Err(oxp_err("preset id and name must be non-empty"));
            }
            validate_entry_path(&preset.entry)?;
            if !is_valid_sha256_hex(&preset.sha256) {
                return Err(oxp_err(format!(
                    "invalid sha256 for preset {:?}",
                    preset.id
                )));
            }
        }
    }
    Ok(())
}
