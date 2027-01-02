//! Plugin registration, inspection, and fault diagnostics on [`Engine`].

use std::sync::Arc;

use oxitone_core::wire::{
    AllowPlugins, ParameterSpec, PluginManifest, RegisterPluginOptions, RegisteredPlugin,
};
use oxitone_core::{codes, OxitoneError, PROTOCOL_VERSION};
use oxitone_graph::{Plugin, PluginKind};
use oxitone_plugin::abi::{OxiPluginEntryV1, ABI_MAJOR};
use oxitone_plugin::{manifest_json_from_meta, StaticPluginEntry};
use oxitone_render::plugins::CPlugin;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::engine::Engine;
#[cfg(target_os = "macos")]
use oxitone_render::vst3::Vst3Plugin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PluginDomain {
    Dynamic,
    Native,
    #[cfg(target_os = "macos")]
    Vst3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginFormat {
    Builtin,
    Oxi,
    Oxp,
    Vst3,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub protocol_version: &'static str,
    pub plugin_id: String,
    pub plugin_version: String,
    pub abi_major: Option<u32>,
    pub format: PluginFormat,
    pub kind: &'static str,
    pub parameters: Vec<ParameterSpec>,
    pub state_schema: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDiagnostic {
    pub plugin_id: String,
    pub plugin_version: String,
    pub faults: u64,
}

impl Engine {
    pub(crate) fn plugin_policy(&self) -> AllowPlugins {
        self.options
            .as_ref()
            .and_then(|o| o.allow_plugins)
            .unwrap_or(if cfg!(debug_assertions) {
                AllowPlugins::Any
            } else {
                AllowPlugins::SignedOnly
            })
    }

    /// Whether an ID/version cannot be registered by `domain`.
    ///
    /// One plugin format owns an ID. A built-in only holds its exact version, so a project can keep
    /// an earlier published build next to the current one. Callers handle their own repeats first.
    fn is_reserved(&self, plugin_id: &str, plugin_version: &str, domain: PluginDomain) -> bool {
        if self
            .plugins
            .lookup_descriptor(plugin_id, plugin_version)
            .is_some()
        {
            return true;
        }
        let in_dynamic = self.dynamic_plugins.keys().any(|(id, _)| id == plugin_id);
        let in_native = self.native_plugins.keys().any(|(id, _)| id == plugin_id);
        #[cfg(target_os = "macos")]
        let in_vst3 = self.vst3_plugins.keys().any(|(id, _)| id == plugin_id);
        match domain {
            #[cfg(target_os = "macos")]
            PluginDomain::Dynamic => in_native || in_vst3,
            #[cfg(target_os = "macos")]
            PluginDomain::Native => in_dynamic || in_vst3,
            #[cfg(target_os = "macos")]
            PluginDomain::Vst3 => in_dynamic || in_native,
            #[cfg(not(target_os = "macos"))]
            PluginDomain::Dynamic => in_native,
            #[cfg(not(target_os = "macos"))]
            PluginDomain::Native => in_dynamic,
        }
    }

    pub(crate) fn register_c_plugin_inner(
        &mut self,
        loaded: Arc<CPlugin>,
    ) -> Result<RegisteredPlugin, OxitoneError> {
        let key = (
            loaded.registration.plugin_id.clone(),
            loaded.registration.plugin_version.clone(),
        );
        if let Some(existing) = self.dynamic_plugins.get(&key) {
            if existing.registration.sha256 != loaded.registration.sha256 {
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "plugin ID/version already registered with a different binary",
                ));
            }
            return Ok(existing.registration.clone());
        }
        if self.is_reserved(&key.0, &key.1, PluginDomain::Dynamic) {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "plugin ID/version is reserved by a built-in or foreign plugin",
            ));
        }
        self.plugins.register(loaded.clone())?;
        let registration = loaded.registration.clone();
        self.dynamic_plugins.insert(key, loaded);
        Ok(registration)
    }

    /// Load and register an external dynamic C ABI 1.0 plugin library.
    #[cfg(not(target_family = "wasm"))]
    pub fn register_plugin(
        &mut self,
        options: &RegisterPluginOptions,
    ) -> Result<RegisteredPlugin, OxitoneError> {
        let policy = self.plugin_policy();
        // SAFETY: native plugin loading follows the engine's explicit signature/hash policy.
        let loaded = unsafe { oxitone_render::plugins::load_plugin(options, policy)? };
        self.register_c_plugin_inner(loaded)
    }

    /// Register a statically linked `oxitone-plugin` type on this engine without loading a dylib.
    pub fn register_embedded_plugin<P: StaticPluginEntry>(
        &mut self,
    ) -> Result<RegisteredPlugin, OxitoneError> {
        let manifest_json = manifest_json_from_meta(&P::META)
            .map_err(|err| OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, err))?;
        let manifest: PluginManifest = serde_json::from_str(&manifest_json)
            .map_err(|err| OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, err.to_string()))?;
        let sha256 = oxitone_core::digest::sha256_text(Sha256::digest(manifest_json.as_bytes()));
        // SAFETY: `P::static_entry()` is generated by `oxitone_plugin` and matches `manifest`.
        let loaded = unsafe {
            oxitone_render::plugins::from_entry(
                P::static_entry().as_ptr(),
                &manifest,
                sha256,
                None,
            )?
        };
        self.register_c_plugin_inner(loaded)
    }

    /// Register a statically linked C ABI 1.0 entry pointer with an explicit manifest.
    ///
    /// # Safety
    /// `entry` and its descriptor/callbacks must obey Plugin ABI 1.0 for the lifetime of this engine.
    pub unsafe fn register_c_entry(
        &mut self,
        entry: *const OxiPluginEntryV1,
        manifest: &PluginManifest,
        sha256: impl Into<String>,
    ) -> Result<RegisteredPlugin, OxitoneError> {
        let loaded =
            unsafe { oxitone_render::plugins::from_entry(entry, manifest, sha256.into(), None)? };
        self.register_c_plugin_inner(loaded)
    }

    /// Register a native Rust `oxitone_graph::Plugin` implementation on this engine.
    pub fn register_native_plugin(&mut self, plugin: Arc<dyn Plugin>) -> Result<(), OxitoneError> {
        let descriptor = plugin.descriptor();
        descriptor.validate()?;
        let key = (
            descriptor.plugin_id.clone(),
            descriptor.plugin_version.clone(),
        );
        if let Some(existing) = self.native_plugins.get(&key) {
            if Arc::ptr_eq(existing, &plugin) {
                return Ok(());
            }
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "native plugin ID/version already registered with a different factory",
            ));
        }
        if self.is_reserved(&key.0, &key.1, PluginDomain::Native) {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "plugin ID/version is reserved by a built-in or foreign plugin",
            ));
        }
        self.plugins.register(plugin.clone())?;
        self.native_plugins.insert(key, plugin);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    /// Register an isolated macOS VST3 plugin using the configured signature policy.
    pub fn register_vst3(
        &mut self,
        options: oxitone_render::vst3::RegistrationOptions,
    ) -> Result<oxitone_render::vst3::Registration, OxitoneError> {
        let policy = self
            .options
            .as_ref()
            .and_then(|o| o.allow_plugins)
            .unwrap_or(AllowPlugins::SignedOnly);
        let plugin = Vst3Plugin::load(options, policy)?;
        let key = (
            plugin.registration.plugin_id.clone(),
            plugin.registration.plugin_version.clone(),
        );
        if let Some(existing) = self.vst3_plugins.get(&key) {
            return Ok(existing.registration.clone());
        }
        if self.is_reserved(&key.0, &key.1, PluginDomain::Vst3) {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "plugin ID is already reserved",
            ));
        }
        self.plugins.register(plugin.clone())?;
        let registration = plugin.registration.clone();
        self.vst3_plugins.insert(key, plugin);
        Ok(registration)
    }

    #[cfg(target_os = "macos")]
    pub fn vst3_registration_info(
        &self,
        plugin_id: &str,
        plugin_version: &str,
    ) -> Option<&oxitone_render::vst3::Registration> {
        self.vst3_plugins
            .get(&(plugin_id.to_string(), plugin_version.to_string()))
            .map(|p| &p.registration)
    }

    pub fn plugin_info(
        &self,
        plugin_id: &str,
        plugin_version: &str,
    ) -> Result<PluginInfo, OxitoneError> {
        let descriptor = self
            .plugins
            .lookup_descriptor(plugin_id, plugin_version)
            .ok_or_else(|| {
                OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, "unknown plugin ID/version")
            })?;
        let key = (plugin_id.to_string(), plugin_version.to_string());
        let mut format = if self.oxp_plugins.contains_key(&key) {
            PluginFormat::Oxp
        } else if self.dynamic_plugins.contains_key(&key) {
            PluginFormat::Oxi
        } else {
            PluginFormat::Builtin
        };
        #[cfg(target_os = "macos")]
        if self.vst3_plugins.contains_key(&key) {
            format = PluginFormat::Vst3;
        }
        Ok(PluginInfo {
            protocol_version: PROTOCOL_VERSION,
            plugin_id: descriptor.plugin_id.clone(),
            plugin_version: descriptor.plugin_version.clone(),
            abi_major: (format != PluginFormat::Vst3).then_some(ABI_MAJOR),
            format,
            kind: match descriptor.kind {
                PluginKind::Instrument => "instrument",
                PluginKind::Effect => "effect",
            },
            parameters: descriptor.parameters.clone(),
            state_schema: descriptor
                .state_schema
                .as_ref()
                .map(|id| id.as_str().to_string()),
        })
    }

    pub fn plugin_diagnostics(&self) -> Vec<PluginDiagnostic> {
        let mut diagnostics: Vec<PluginDiagnostic> = self
            .dynamic_plugins
            .values()
            .map(|p| PluginDiagnostic {
                plugin_id: p.registration.plugin_id.clone(),
                plugin_version: p.registration.plugin_version.clone(),
                faults: p.fault_count(),
            })
            .collect();
        #[cfg(target_os = "macos")]
        diagnostics.extend(self.vst3_plugins.values().map(|p| PluginDiagnostic {
            plugin_id: p.registration.plugin_id.clone(),
            plugin_version: p.registration.plugin_version.clone(),
            faults: p.fault_count(),
        }));
        diagnostics.sort_by(|a, b| {
            (&a.plugin_id, &a.plugin_version).cmp(&(&b.plugin_id, &b.plugin_version))
        });
        diagnostics
    }
}
