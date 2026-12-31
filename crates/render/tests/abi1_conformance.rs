//! ABI 1.0 end-to-end conformance tests:
//! - structured state validation (`validate_config`) & error reporting
//! - bounded version migration (`migrate_config`)
//! - host-prepared `SamplePcm` resource leases (retained until after `dispose`)
//! - overlapping same-pitch voice isolation via `NoteEvent.event_token`
//! - zero heap allocations in `process` & `reset_with_reason`

#[path = "common/allocations.rs"]
mod allocations;
mod common;

use oxitone_core::wire::{
    AllowPlugins, PluginManifest, PluginResourceSlotSpec, RegisterPluginOptions,
};
use oxitone_graph::{
    HostContext, NoteEvent, NoteEventKind, Plugin, PluginResources, PreparedResource,
    ProcessContext, ResetReason,
};
use oxitone_render::plugins::load_plugin;
use oxitone_samples::PreparedSample;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

fn compile_abi1_fixture() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = common::out_dir(&format!("abi1-{}", std::process::id()));
    let path = dir.join(format!("abi1_conformance{}", std::env::consts::DLL_SUFFIX));
    let out = Command::new("cc")
        .args([
            "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC",
        ])
        .arg("-I")
        .arg(root.join("include"))
        .arg(root.join("crates/render/tests/fixtures/abi1_conformance.c"))
        .arg("-o")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    path
}

fn manifest() -> PluginManifest {
    PluginManifest {
        plugin_id: "fixture.abi1_sampler".into(),
        plugin_version: "1.0.0".into(),
        abi_major: 1,
        abi_minor: 0,
        min_host_version: "0.1.0".into(),
        max_host_version_exclusive: None,
        kind: "instrument".into(),
        input_layout: "none".into(),
        output_layout: "stereo".into(),
        parameters: vec![],
        sidechain_input: false,
        reports_tail: true,
        supports_state: Some(true),
        supports_resources: Some(true),
        config_migrate: Some(true),
        dynamic_resources: None,
        audio_passthrough: None,
        audio_tap: None,
        ui_only_params: None,
        transport_aware: None,
        midi_input: None,
        midi_output: None,
        prefer_isolation: None,
        initial_params_in_create: None,
        state_schema: Some("fixture.abi1_sampler.state@1".into()),
        resources: Some(vec![PluginResourceSlotSpec {
            id: "sample".into(),
            kind: "samplePcm".into(),
            required: true,
        }]),
        max_polyphony: Some(8),
    }
}

#[test]
fn abi1_state_migration_resource_leases_and_event_tokens_work_allocation_free() {
    let lib = compile_abi1_fixture();
    let plugin = unsafe {
        load_plugin(
            &RegisterPluginOptions {
                library_path: lib.display().to_string(),
                expected_hash: None,
                manifest: manifest(),
            },
            AllowPlugins::Any,
        )
    }
    .unwrap();

    // 1. State validation accepts valid values and surfaces custom errors on rejection.
    assert!(plugin
        .validate_config(&serde_json::json!({ "scale": 0.5 }))
        .is_ok());
    let err = plugin
        .validate_config(&serde_json::json!({ "scale": 5.0 }))
        .unwrap_err();
    assert_eq!(err.code, "PluginConfigInvalid");
    assert!(
        err.message.contains("scale"),
        "unexpected error: {}",
        err.message
    );

    // 2. Bounded configuration migration transforms older versions cleanly.
    let migrated = plugin
        .migrate_config("0.9.0", &serde_json::json!({ "scale": 0.5 }))
        .unwrap();
    assert_eq!(migrated["migrated"], serde_json::json!(true));
    assert!((migrated["scale"].as_f64().unwrap() - 0.5).abs() < 1e-6);

    // 3. Prepared SamplePcm resource lease stays live inside the instance even after plugin drop.
    let pcm = Arc::new(PreparedSample::from_pcm(
        vec![vec![0.4f32; 64], vec![0.4f32; 64]],
        48_000,
    ));
    let mut resources = PluginResources::new();
    resources.insert("sample".into(), PreparedResource::SamplePcm(pcm));

    let host = HostContext {
        sample_rate: 48_000.0,
        max_block_size: 16,
    };
    let mut instance = plugin
        .try_create_with_resources(
            &host,
            &BTreeMap::new(),
            Some(&serde_json::json!({ "scale": 0.5 })),
            &resources,
        )
        .unwrap();
    drop(resources);
    drop(plugin);
    instance.try_prepare(48_000.0, 16).unwrap();

    // 4. Overlapping same-pitch voices are isolated by `event_token` and processed with 0 heap allocs!
    let notes = [
        NoteEvent {
            frame_offset: 0,
            kind: NoteEventKind::NoteOn,
            pitch: 60,
            velocity: 1.0,
            event_token: 101,
        },
        NoteEvent {
            frame_offset: 2,
            kind: NoteEventKind::NoteOn,
            pitch: 60,
            velocity: 0.5,
            event_token: 202,
        },
        NoteEvent {
            frame_offset: 4,
            kind: NoteEventKind::NoteOff,
            pitch: 60,
            velocity: 0.0,
            event_token: 101,
        },
    ];
    let mut l = [0.0f32; 8];
    let mut r = [0.0f32; 8];
    let (allocs, frees) = allocations::count(|| {
        instance.process(&mut ProcessContext {
            frames: 8,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut l, &mut r],
            note_events: &notes,
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
    });
    assert_eq!((allocs, frees), (0, 0));
    assert!((l[0] - 0.2).abs() < 1e-6);
    assert!((l[1] - 0.2).abs() < 1e-6);
    assert!((l[2] - 0.3).abs() < 1e-6);
    assert!((l[3] - 0.3).abs() < 1e-6);
    for sample in &l[4..8] {
        assert!((*sample - 0.1).abs() < 1e-6, "got {sample}");
    }
    assert_eq!(l, r);

    // 5. Explicit reset reason clears active voices with zero allocations.
    let (allocs2, frees2) = allocations::count(|| {
        instance.reset_with_reason(ResetReason::Seek);
    });
    assert_eq!((allocs2, frees2), (0, 0));
    assert_eq!(instance.tail_frames(), 0);
}
