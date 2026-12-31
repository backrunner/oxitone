//! Standalone single-plugin ABI 1.0 dynamic library wrapper for any first-party
//! Oxitone instrument, effect, or visualizer (`OXITONE_OXP_PLUGIN_ID`).
//!
//! Building with `OXITONE_OXP_PLUGIN_ID=oxitone.wavetable cargo build -p oxitone-oxp-builtin`
//! emits a self-contained dynamic library exporting `oxitone_plugin_entry_v1` for
//! packaging into an independent `oxitone.wavetable.oxp` archive or bundle.

use std::sync::Arc;

use oxitone_core::wire::PluginManifest;
use oxitone_graph::abi_c::OxiPluginEntryV1;
use oxitone_graph::abi_export::export_singleton_entry;
use oxitone_graph::Plugin;

include!(concat!(env!("OUT_DIR"), "/versions.rs"));

/// First-party plugin ID baked into this cdylib artifact at compile time.
pub const SELECTED_PLUGIN_ID: &str = env!("OXITONE_SELECTED_PLUGIN_ID");

/// Look up any first-party Oxitone instrument, effect, or visualizer plugin by ID.
pub fn lookup_builtin(plugin_id: &str) -> Option<Arc<dyn Plugin>> {
    if let Some(plugin) = oxitone_instruments::plugin_by_id(plugin_id) {
        return Some(plugin);
    }
    oxitone_mixer::plugin_by_id(plugin_id).map(Arc::from)
}

/// Sorted list of every first-party plugin ID available for standalone `.oxp` packaging.
pub fn all_builtin_plugin_ids() -> Vec<String> {
    let mut ids: Vec<String> = oxitone_instruments::builtin_plugins()
        .into_iter()
        .map(|plugin| plugin.descriptor().plugin_id.clone())
        .chain(
            oxitone_mixer::builtin_effect_plugins()
                .into_iter()
                .map(|plugin| plugin.descriptor().plugin_id.clone()),
        )
        .chain(
            oxitone_mixer::builtin_visualizer_plugins()
                .into_iter()
                .map(|plugin| plugin.descriptor().plugin_id.clone()),
        )
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Build the canonical ABI 1.0 [`PluginManifest`] for any first-party plugin ID.
pub fn builtin_manifest(plugin_id: &str) -> Option<PluginManifest> {
    let plugin = lookup_builtin(plugin_id)?;
    let mut manifest = plugin.descriptor().to_manifest(env!("CARGO_PKG_VERSION"));
    manifest.plugin_version = standalone_version(plugin_id)?.to_owned();
    Some(manifest)
}

fn build_selected() -> Arc<dyn Plugin> {
    lookup_builtin(SELECTED_PLUGIN_ID).unwrap_or_else(|| {
        panic!("unknown OXITONE_OXP_PLUGIN_ID: {SELECTED_PLUGIN_ID:?}");
    })
}

/// C ABI 1.0 entrypoint exported by the standalone `.oxp` dynamic library.
#[no_mangle]
pub extern "C" fn oxitone_plugin_entry_v1() -> *const OxiPluginEntryV1 {
    export_singleton_entry(
        build_selected,
        env!("CARGO_PKG_VERSION"),
        env!("OXITONE_STANDALONE_VERSION"),
    )
}
