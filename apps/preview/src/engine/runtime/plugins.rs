//! Control-thread registration for both in-process C plugins and isolated VST3 plugins.
use crate::{
    engine::wire,
    plugin::catalog::{Libraries, LibraryInfo},
};
use oxitone_core::{
    codes,
    wire::{AllowPlugins, RegisterOxpOptions, RegisterPluginOptions},
    OxitoneError,
};
use oxitone_graph::PluginRegistry;
use oxitone_render::{
    builtin_registry,
    plugins::{load_plugin, CPlugin},
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct LoadedPlugins {
    native: Vec<Arc<CPlugin>>,
    #[cfg(target_os = "macos")]
    vst3: Vec<Arc<oxitone_render::vst3::Vst3Plugin>>,
}
impl LoadedPlugins {
    pub fn load(
        native: Vec<RegisterPluginOptions>,
        oxp: Vec<RegisterOxpOptions>,
        vst3: Vec<serde_json::Value>,
        policy: AllowPlugins,
        load_builtins: bool,
    ) -> Result<(PluginRegistry, Self, Libraries), OxitoneError> {
        let mut registry = if load_builtins {
            builtin_registry()?
        } else {
            PluginRegistry::new()
        };
        let mut loaded = Self::default();
        let mut libraries = Libraries::new();
        for options in native {
            if (load_builtins && options.manifest.plugin_id.starts_with("oxitone."))
                || registry
                    .lookup_descriptor(
                        &options.manifest.plugin_id,
                        &options.manifest.plugin_version,
                    )
                    .is_some()
            {
                return Err(wire::invalid("duplicate or reserved plugin ID/version"));
            }
            let plugin = unsafe { load_plugin(&options, policy)? };
            registry.register(plugin.clone())?;
            libraries.insert(
                (
                    options.manifest.plugin_id.clone(),
                    options.manifest.plugin_version.clone(),
                ),
                LibraryInfo {
                    path: options.library_path.clone(),
                    sha256: plugin.registration.sha256.clone(),
                    display_name: None,
                },
            );
            loaded.native.push(plugin);
        }
        let mut oxp_hashes: HashMap<(String, String), (String, String)> = HashMap::new();
        for options in oxp {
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
            let manifest = pkg.manifest();
            let pm = &manifest.plugin.manifest;
            if load_builtins && pm.plugin_id.starts_with("oxitone.") {
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "OXP plugin ID uses reserved oxitone. namespace",
                ));
            }
            let mat = pkg.materialize_target(options.target.as_deref(), None)?;
            let art = manifest.targets.get(&mat.target).ok_or_else(|| {
                OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "selected OXP target missing from manifest",
                )
            })?;
            if art.format != "cdylib" {
                return Err(OxitoneError::new(
                    codes::PLUGIN_ABI_MISMATCH,
                    format!(
                        "native preview requires cdylib OXP target, got {:?}",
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
                        "OXP binary SHA-256 mismatch",
                    ));
                }
            }
            let key = (pm.plugin_id.clone(), pm.plugin_version.clone());
            if let Some((prev_oxp, prev_bin)) = oxp_hashes.get(&key) {
                if prev_oxp.eq_ignore_ascii_case(&oxp_sha256)
                    && prev_bin.eq_ignore_ascii_case(&mat.binary_sha256)
                {
                    continue;
                }
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "OXP plugin ID/version already registered with a different hash",
                ));
            }
            if registry
                .lookup_descriptor(&pm.plugin_id, &pm.plugin_version)
                .is_some()
            {
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "duplicate or reserved OXP plugin ID/version",
                ));
            }
            let reg_opts = RegisterPluginOptions {
                library_path: mat.library_path.display().to_string(),
                expected_hash: Some(mat.binary_sha256.clone()),
                manifest: pm.clone(),
            };
            let plugin = unsafe { load_plugin(&reg_opts, policy)? };
            registry.register(plugin.clone())?;
            oxp_hashes.insert(key.clone(), (oxp_sha256.clone(), mat.binary_sha256.clone()));
            libraries.insert(
                key,
                LibraryInfo {
                    path: options.path,
                    sha256: oxp_sha256,
                    display_name: Some(manifest.plugin.display_name.clone()),
                },
            );
            loaded.native.push(plugin);
        }
        for value in vst3 {
            #[cfg(target_os = "macos")]
            {
                let options: oxitone_render::vst3::RegistrationOptions =
                    serde_json::from_value(value).map_err(|e| wire::invalid(&e.to_string()))?;
                let path = options.source.bundle_path.clone();
                let plugin = oxitone_render::vst3::Vst3Plugin::load(options, policy)?;
                let registration = &plugin.registration;
                if registry
                    .lookup_descriptor(&registration.plugin_id, &registration.plugin_version)
                    .is_some()
                {
                    return Err(wire::invalid("duplicate or reserved VST3 ID/version"));
                }
                registry.register(plugin.clone())?;
                libraries.insert(
                    (
                        registration.plugin_id.clone(),
                        registration.plugin_version.clone(),
                    ),
                    LibraryInfo {
                        path,
                        sha256: registration.sha256.clone(),
                        display_name: Some(plugin.display_name().into()),
                    },
                );
                loaded.vst3.push(plugin);
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = value;
                return Err(OxitoneError::new(
                    "PluginCapabilityUnsupported",
                    "VST3 requires macOS",
                ));
            }
        }
        Ok((registry, loaded, libraries))
    }
    pub fn faults(&self) -> (u64, String) {
        let mut counts: Vec<_> = self
            .native
            .iter()
            .map(|p| (&p.registration.plugin_id, p.fault_count()))
            .collect();
        #[cfg(target_os = "macos")]
        counts.extend(
            self.vst3
                .iter()
                .map(|p| (&p.registration.plugin_id, p.fault_count())),
        );
        (
            counts.iter().map(|(_, count)| *count).sum(),
            counts
                .into_iter()
                .filter(|(_, count)| *count > 0)
                .map(|(id, count)| format!("{id}: {count}"))
                .collect::<Vec<_>>()
                .join(", "),
        )
    }
}
