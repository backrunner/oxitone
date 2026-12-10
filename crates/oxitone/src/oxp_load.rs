//! Standalone `.oxp` package registration on [`Engine`].

use std::path::Path;

use oxitone_core::wire::{RegisterOxpOptions, RegisterPluginOptions, RegisteredOxp};
use oxitone_core::{codes, OxitoneError};

use crate::engine::Engine;

impl Engine {
    /// Verify, materialize, and register a standalone `.oxp` package (solid OXP1 or bundle).
    #[cfg(not(target_family = "wasm"))]
    pub fn register_oxp(
        &mut self,
        options: &RegisterOxpOptions,
    ) -> Result<RegisteredOxp, OxitoneError> {
        let pkg = oxitone_oxp::OxpPackage::open(Path::new(&options.path))?;
        pkg.verify()?;
        let oxp_sha256 = pkg.oxp_sha256();
        if let Some(expected) = &options.expected_oxp_hash {
            if expected.len() != 64 || !expected.eq_ignore_ascii_case(&oxp_sha256) {
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "OXP package SHA-256 mismatch",
                ));
            }
        }
        let mat = pkg.materialize_target(options.target.as_deref(), None)?;
        let art = pkg.manifest().targets.get(&mat.target).ok_or_else(|| {
            OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "selected OXP target missing from manifest",
            )
        })?;
        if art.format != "cdylib" {
            return Err(OxitoneError::new(
                codes::PLUGIN_ABI_MISMATCH,
                format!(
                    "native engine requires cdylib OXP target, got {:?}",
                    art.format
                ),
            ));
        }
        if let Some(sym) = &art.symbol {
            if sym != "oxitone_plugin_entry_v1" {
                return Err(OxitoneError::new(
                    codes::PLUGIN_ABI_MISMATCH,
                    format!("unsupported OXP entry symbol {sym:?}"),
                ));
            }
        }
        if let Some(expected) = &options.expected_binary_hash {
            if expected.len() != 64 || !expected.eq_ignore_ascii_case(&mat.binary_sha256) {
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "OXP target binary SHA-256 mismatch",
                ));
            }
        }
        let manifest = pkg.manifest();
        let reg_opts = RegisterPluginOptions {
            library_path: mat.library_path.display().to_string(),
            expected_hash: Some(mat.binary_sha256.clone()),
            manifest: manifest.plugin.manifest.clone(),
        };
        let policy = self.plugin_policy();
        // SAFETY: `oxitone_oxp` verified the container, manifest, and target binary SHA-256,
        // and `load_plugin` enforces signature policy and ABI 1.0 descriptor parity.
        let loaded = unsafe { oxitone_render::plugins::load_plugin(&reg_opts, policy)? };
        self.register_c_plugin_inner(loaded)?;
        let report = RegisteredOxp {
            plugin_id: manifest.plugin.manifest.plugin_id.clone(),
            plugin_version: manifest.plugin.manifest.plugin_version.clone(),
            display_name: manifest.plugin.display_name.clone(),
            vendor: manifest.plugin.vendor.clone(),
            format: mat.format,
            target: mat.target,
            oxp_sha256,
            binary_sha256: mat.binary_sha256,
            resolved_library_path: mat.library_path.display().to_string(),
        };
        self.oxp_plugins.insert(
            (report.plugin_id.clone(), report.plugin_version.clone()),
            report.clone(),
        );
        Ok(report)
    }
}
