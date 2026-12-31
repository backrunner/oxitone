//! Verifies that every first-party Oxitone plugin conforms to Plugin ABI 1.0 and that
//! exporting a built-in plugin through `oxitone-oxp-builtin`'s C ABI 1.0 entrypoint on a
//! `load_builtins: false` engine produces bit-exact audio parity with the embedded engine.

#[path = "parity/fixture.rs"]
mod fixture;

use fixture::{parity_snapshot, TestTonePlugin};
use oxitone::wire::AllowPlugins;
use oxitone::{AudioBackend, Engine, EngineOptions, PluginFormat, RenderOptions};
use oxitone_oxp_builtin::{
    all_builtin_plugin_ids, builtin_manifest, lookup_builtin, oxitone_plugin_entry_v1,
    SELECTED_PLUGIN_ID,
};
use std::path::PathBuf;

#[test]
fn all_52_builtin_plugins_export_valid_abi1_manifests() {
    let ids = all_builtin_plugin_ids();
    assert_eq!(ids.len(), 52, "expected all 52 built-in plugins");
    let official: serde_json::Value =
        serde_json::from_str(include_str!("../../../registry/official.json")).unwrap();
    let versions = official["versions"].as_object().unwrap();
    assert_eq!(versions.len(), ids.len() + 2);
    for id in &ids {
        let plugin = lookup_builtin(id).unwrap_or_else(|| panic!("missing builtin {id}"));
        plugin
            .descriptor()
            .validate()
            .unwrap_or_else(|err| panic!("invalid descriptor for {id}: {err}"));
        let manifest = builtin_manifest(id).unwrap_or_else(|| panic!("missing manifest for {id}"));
        assert_eq!(manifest.abi_major, 1, "manifest for {id} must be ABI 1.0");
        assert_eq!(manifest.plugin_id, *id);
        assert_eq!(versions[id], manifest.plugin_version);
    }
}

#[test]
fn standalone_builtin_abi1_entry_matches_embedded_engine_bitwise() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/oxp-builtin-parity")
        .join(format!("pid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let manifest = builtin_manifest(SELECTED_PLUGIN_ID).unwrap();
    let snap = parity_snapshot(&manifest.kind);

    // 1. Embedded engine (load_builtins = true).
    let mut embedded = Engine::new(Some(EngineOptions {
        audio_backend: Some(AudioBackend::Simulated),
        allow_plugins: Some(AllowPlugins::Any),
        load_builtins: Some(true),
        ..Default::default()
    }))
    .unwrap();
    embedded
        .register_native_plugin(std::sync::Arc::new(TestTonePlugin::new()))
        .unwrap();
    let embedded_wav = dir.join("embedded.wav");
    let mut embedded_opts = RenderOptions::new(&embedded_wav);
    embedded_opts.master_limiter = false;
    let embedded_report = embedded.render_wav(&snap, &embedded_opts, None).unwrap();
    assert!(embedded_report.files[0].peak_dbfs > -40.0);

    // 2. Decoupled engine (load_builtins = false) loading the selected plugin solely via C ABI 1.0.
    let mut standalone = snap.clone();
    let channel = &mut standalone.channels[0];
    if manifest.kind == "instrument" {
        channel
            .instrument
            .plugin_version
            .clone_from(&manifest.plugin_version);
    } else {
        channel.effect_chain[0]
            .plugin_version
            .clone_from(&manifest.plugin_version);
    }
    let mut decoupled = Engine::new(Some(EngineOptions {
        audio_backend: Some(AudioBackend::Simulated),
        allow_plugins: Some(AllowPlugins::Any),
        load_builtins: Some(false),
        ..Default::default()
    }))
    .unwrap();
    decoupled
        .register_native_plugin(std::sync::Arc::new(TestTonePlugin::new()))
        .unwrap();
    assert!(
        decoupled
            .plugin_info(SELECTED_PLUGIN_ID, &manifest.plugin_version)
            .is_err(),
        "load_builtins: false must start with zero built-ins"
    );
    let entry = oxitone_plugin_entry_v1();
    // SAFETY: `oxitone_plugin_entry_v1` returns a static ABI 1.0 entry backed by `ExportedState`.
    unsafe {
        decoupled
            .register_c_entry(entry, &manifest, "a".repeat(64))
            .unwrap();
    }
    let info = decoupled
        .plugin_info(SELECTED_PLUGIN_ID, &manifest.plugin_version)
        .unwrap();
    assert_eq!(info.format, PluginFormat::Oxi);
    assert_eq!(info.abi_major, Some(1));

    let decoupled_wav = dir.join("decoupled.wav");
    let mut decoupled_opts = RenderOptions::new(&decoupled_wav);
    decoupled_opts.master_limiter = false;
    decoupled
        .render_wav(&standalone, &decoupled_opts, None)
        .unwrap();

    let embedded_bytes = std::fs::read(&embedded_wav).unwrap();
    let decoupled_bytes = std::fs::read(&decoupled_wav).unwrap();
    assert_eq!(
        embedded_bytes, decoupled_bytes,
        "standalone ABI 1.0 export must match embedded built-in WAV output bitwise"
    );

    // Regression: when `oxitone.limiter` is provided via C ABI 1.0 on a `load_builtins: false`
    // engine, `master_limiter = true` must use `try_create_v3` cleanly without faulting on
    // zero-frame priming and match the embedded master limiter bitwise.
    if SELECTED_PLUGIN_ID == "oxitone.limiter" {
        let embedded_lim_wav = dir.join("embedded-limiter.wav");
        let mut emb_lim = RenderOptions::new(&embedded_lim_wav);
        emb_lim.master_limiter = true;
        embedded.render_wav(&snap, &emb_lim, None).unwrap();

        let decoupled_lim_wav = dir.join("decoupled-limiter.wav");
        let mut dec_lim = RenderOptions::new(&decoupled_lim_wav);
        dec_lim.master_limiter = true;
        decoupled.render_wav(&standalone, &dec_lim, None).unwrap();

        assert_eq!(
            std::fs::read(&embedded_lim_wav).unwrap(),
            std::fs::read(&decoupled_lim_wav).unwrap(),
            "master_limiter over C ABI 1.0 must match embedded master limiter bitwise"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
