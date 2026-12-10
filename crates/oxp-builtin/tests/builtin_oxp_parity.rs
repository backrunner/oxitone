//! Verifies that every first-party Oxitone plugin conforms to Plugin ABI 1.0 and that
//! exporting a built-in plugin through `oxitone-oxp-builtin`'s C ABI 1.0 entrypoint on a
//! `load_builtins: false` engine produces bit-exact audio parity with the embedded engine.

use std::collections::BTreeMap;
use std::path::PathBuf;

use oxitone::wire::{
    AllowPlugins, ChannelSpec, EffectRef, InstrumentRef, NoteSpec, PatternClipSpec, PatternSpec,
    TempoSegment, TimeSignatureSegment, TrackSpec,
};
use oxitone::{
    AudioBackend, Beat, ChannelLayout, Engine, EngineOptions, HostContext, Plugin,
    PluginCapabilities, PluginDescriptor, PluginFormat, PluginInstance, ProcessContext,
    ProjectSnapshot, RenderOptions, PROTOCOL_VERSION,
};
use oxitone_oxp_builtin::{
    all_builtin_plugin_ids, builtin_manifest, lookup_builtin, oxitone_plugin_entry_v1,
    SELECTED_PLUGIN_ID,
};

struct TestTonePlugin(PluginDescriptor);

impl TestTonePlugin {
    fn new() -> Self {
        Self(PluginDescriptor {
            plugin_id: "test.parity.tone".into(),
            plugin_version: "1.0.0".into(),
            kind: oxitone::PluginKind::Instrument,
            input_layout: ChannelLayout::None,
            output_layout: ChannelLayout::Stereo,
            parameters: vec![],
            capabilities: PluginCapabilities::default(),
            resources: vec![],
            state_schema: None,
            max_polyphony: Some(4),
        })
    }
}

impl Plugin for TestTonePlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.0
    }
    fn create(&self, _host: &HostContext) -> Box<dyn PluginInstance> {
        struct Inst {
            sr: f64,
            phase: f64,
            active: bool,
        }
        impl PluginInstance for Inst {
            fn prepare(&mut self, sr: f64, _max_block: u32) {
                self.sr = sr;
            }
            fn process(&mut self, ctx: &mut ProcessContext<'_>) {
                for ev in ctx.note_events {
                    self.active = matches!(ev.kind, oxitone::NoteEventKind::NoteOn);
                }
                for f in 0..ctx.frames {
                    let s = if self.active {
                        (self.phase.sin() * 0.4) as f32
                    } else {
                        0.0
                    };
                    self.phase += std::f64::consts::TAU * 440.0 / self.sr.max(1.0);
                    ctx.outputs[0][f] = s;
                    ctx.outputs[1][f] = s;
                }
            }
            fn reset(&mut self) {
                self.phase = 0.0;
                self.active = false;
            }
            fn tail_frames(&self) -> u64 {
                0
            }
            fn latency_frames(&self) -> u64 {
                0
            }
        }
        Box::new(Inst {
            sr: 48_000.0,
            phase: 0.0,
            active: false,
        })
    }
}

fn parity_snapshot(kind: &str) -> ProjectSnapshot {
    let beat = |n, d| Beat::new(n, d).unwrap();
    ProjectSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        revision: 1,
        id: "prj_builtin_oxp_parity".into(),
        name: None,
        sample_rate: 48_000,
        block_size: 128,
        seed: 42,
        tempo_map: vec![TempoSegment {
            start_beat: Beat::ZERO,
            bpm: 124.0,
            curve: None,
        }],
        time_signature_map: vec![TimeSignatureSegment {
            start_bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        markers: vec![],
        tracks: vec![TrackSpec {
            id: "trk_1".into(),
            name: None,
            channel_ids: vec!["chn_1".into()],
            tempo: None,
            pattern_clip_ids: vec!["pcl_1".into()],
            sample_clip_ids: vec![],
            enabled: None,
            mute: None,
            solo: None,
            midi_channel: None,
        }],
        patterns: vec![PatternSpec {
            id: "pat_1".into(),
            name: None,
            length_beats: beat(4, 1),
            notes: vec![
                NoteSpec {
                    id: None,
                    pitch: 60,
                    start: beat(0, 1),
                    duration: beat(1, 1),
                    velocity: 0.85,
                    off_velocity: None,
                    chance: None,
                    voice: None,
                    tags: None,
                    origin_key: None,
                },
                NoteSpec {
                    id: None,
                    pitch: 67,
                    start: beat(1, 1),
                    duration: beat(3, 2),
                    velocity: 0.75,
                    off_velocity: None,
                    chance: None,
                    voice: None,
                    tags: None,
                    origin_key: None,
                },
            ],
            parts: None,
        }],
        pattern_clips: vec![PatternClipSpec {
            id: "pcl_1".into(),
            pattern_id: "pat_1".into(),
            track_id: "trk_1".into(),
            start_beat: beat(0, 1),
            duration_beats: Some(beat(4, 1)),
            source_offset_beats: None,
            loop_count: None,
            last_beat: None,
            transpose: None,
            velocity_scale: None,
            probability: None,
            source_seed: None,
            enabled: None,
        }],
        sample_clips: vec![],
        samples: vec![],
        channels: vec![ChannelSpec {
            output_routes: None,
            midi_routes: None,
            id: "chn_1".into(),
            name: None,
            instrument: if kind == "instrument" {
                InstrumentRef {
                    instance_id: None,
                    plugin_id: SELECTED_PLUGIN_ID.into(),
                    plugin_version: "1.0.0".into(),
                    parameters: BTreeMap::new(),
                    resources: None,
                    state: None,
                }
            } else {
                InstrumentRef {
                    instance_id: None,
                    plugin_id: "test.parity.tone".into(),
                    plugin_version: "1.0.0".into(),
                    parameters: BTreeMap::new(),
                    resources: None,
                    state: None,
                }
            },
            effect_chain: if kind == "effect" {
                vec![EffectRef {
                    instance_id: None,
                    plugin_id: SELECTED_PLUGIN_ID.into(),
                    plugin_version: "1.0.0".into(),
                    parameters: BTreeMap::new(),
                    resources: None,
                    state: None,
                    bypass: None,
                    mix: None,
                }]
            } else {
                vec![]
            },
            level: 0.9,
            pan: -0.1,
            swing: None,
            mixer_channel_id: "mix_master".into(),
            mute: None,
            solo: None,
        }],
        mixer_channels: vec![],
        automation: vec![],
        automation_clips: None,
    }
}

#[test]
fn all_52_builtin_plugins_export_valid_abi1_manifests() {
    let ids = all_builtin_plugin_ids();
    assert_eq!(ids.len(), 52, "expected all 52 built-in plugins");
    for id in &ids {
        let plugin = lookup_builtin(id).unwrap_or_else(|| panic!("missing builtin {id}"));
        plugin
            .descriptor()
            .validate()
            .unwrap_or_else(|err| panic!("invalid descriptor for {id}: {err}"));
        let manifest = builtin_manifest(id).unwrap_or_else(|| panic!("missing manifest for {id}"));
        assert_eq!(manifest.abi_major, 1, "manifest for {id} must be ABI 1.0");
        assert_eq!(manifest.plugin_id, *id);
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
        decoupled.plugin_info(SELECTED_PLUGIN_ID, "1.0.0").is_err(),
        "load_builtins: false must start with zero built-ins"
    );
    let entry = oxitone_plugin_entry_v1();
    // SAFETY: `oxitone_plugin_entry_v1` returns a static ABI 1.0 entry backed by `ExportedState`.
    unsafe {
        decoupled
            .register_c_entry(entry, &manifest, "a".repeat(64))
            .unwrap();
    }
    let info = decoupled.plugin_info(SELECTED_PLUGIN_ID, "1.0.0").unwrap();
    assert_eq!(info.format, PluginFormat::Oxi);
    assert_eq!(info.abi_major, Some(1));

    let decoupled_wav = dir.join("decoupled.wav");
    let mut decoupled_opts = RenderOptions::new(&decoupled_wav);
    decoupled_opts.master_limiter = false;
    decoupled.render_wav(&snap, &decoupled_opts, None).unwrap();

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
        decoupled.render_wav(&snap, &dec_lim, None).unwrap();

        assert_eq!(
            std::fs::read(&embedded_lim_wav).unwrap(),
            std::fs::read(&decoupled_lim_wav).unwrap(),
            "master_limiter over C ABI 1.0 must match embedded master limiter bitwise"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
