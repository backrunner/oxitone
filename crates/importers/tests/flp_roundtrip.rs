//! End-to-end offline integration tests for FLP/.zip import, portable loading, deterministic
//! offline WAV rendering, and multi-format registry extensibility. Never opens an audio device.

mod common;

use std::fs;
use std::path::Path;

use oxitone::{Engine, LoadedProject, RenderOptions};
use oxitone_core::codes;
use oxitone_importers::{
    import_project, import_project_with_registry, DiagnosticCollector, ImportOptions,
    ImporterDescriptor, ImporterRegistry, OutputFormat, PluginImportMode, ProjectImporter,
};

#[test]
fn standalone_flp_imports_compiles_and_renders_deterministically_offline() {
    let dir = tempfile::tempdir().unwrap();
    let samples_dir = dir.path().join("samples");
    fs::create_dir_all(&samples_dir).unwrap();
    fs::write(
        samples_dir.join("kick.wav"),
        common::make_sine_wav(110.0, 4800),
    )
    .unwrap();

    // Use a Windows-style sample path to prove cross-platform basename fallback resolution.
    let flp_path = dir.path().join("synthetic.flp");
    fs::write(
        &flp_path,
        common::make_full_synthetic_flp(r"C:\Users\Artist\Samples\Drums\kick.wav", true),
    )
    .unwrap();

    let out_dir = dir.path().join("out-project");
    let mut opts = ImportOptions::new(&flp_path, &out_dir);
    opts.output_format = OutputFormat::Both;
    opts.sample_search_dirs.push(samples_dir);
    opts.verify = true;

    let res = import_project(&opts).expect("import should succeed");
    assert!(res.report.verified);
    assert_eq!(res.report.source_format, "flp");
    assert_eq!(res.report.summary.samples, 1);
    // 2 playable channels (Sampler + 3x Osc) + 1 AudioClip carrier channel
    assert_eq!(res.report.summary.channels, 3);
    assert!(res.report.summary.automation_clips >= 2);
    assert!(out_dir.join("oxitone.json").is_file());
    assert!(out_dir.join("src/song.ts").is_file());
    assert!(out_dir.join("src/mix.ts").is_file());
    assert!(out_dir.join("src/channels.ts").is_file());
    assert!(out_dir.join("src/patterns/index.ts").is_file());
    assert!(out_dir.join("src/arrangement.ts").is_file());
    assert!(out_dir.join("src/automation.ts").is_file());
    assert!(out_dir.join("oxitone.project.json").is_file());
    assert!(out_dir.join("import-report.json").is_file());

    // Emitted TS must never leak entity IDs or UUID decorators and must map FL plugins to OXP.
    let song_ts = fs::read_to_string(out_dir.join("src/song.ts")).unwrap();
    assert!(!song_ts.contains("prj_imported"));
    assert!(song_ts.contains("project.setTempo(124)"));

    let mix_ts = fs::read_to_string(out_dir.join("src/mix.ts")).unwrap();
    assert!(mix_ts.contains("sidechain: true"));
    assert!(mix_ts.contains("ratio: 1"));
    assert!(mix_ts.contains("effect(\"eq\""));
    assert!(mix_ts.contains("effect(\"reverb\""));

    let channels_ts = fs::read_to_string(out_dir.join("src/channels.ts")).unwrap();
    assert!(channels_ts.contains("oscA:"));
    assert!(channels_ts.contains("oscB:"));
    assert!(channels_ts.contains("oscC:"));

    // Portable manifest must pass Oxitone's strict SHA-256 + protocol loader and render identically twice.
    let loaded = LoadedProject::open(&out_dir).expect("LoadedProject::open should succeed");
    let engine = Engine::new(None).unwrap();
    let wav_a = dir.path().join("render-a.wav");
    let wav_b = dir.path().join("render-b.wav");
    let rep_a = engine
        .render_wav_for_project(&loaded, &RenderOptions::new(wav_a.clone()))
        .expect("offline render A");
    let rep_b = engine
        .render_wav_for_project(&loaded, &RenderOptions::new(wav_b.clone()))
        .expect("offline render B");

    assert!(
        rep_a.files[0].peak_dbfs > -40.0,
        "expected audible non-silent render"
    );
    assert_eq!(rep_a.files[0].peak_dbfs, rep_b.files[0].peak_dbfs);
    assert_eq!(fs::read(&wav_a).unwrap(), fs::read(&wav_b).unwrap());
}

#[test]
fn zipped_loop_package_extracts_embedded_samples_and_renders() {
    let dir = tempfile::tempdir().unwrap();
    let flp_bytes = common::make_full_synthetic_flp("kick.wav", true);
    let wav_bytes = common::make_sine_wav(90.0, 4800);
    let zip_bytes = common::build_deflate_zip(&[
        ("Synthetic Horizon.flp", &flp_bytes),
        ("kick.wav", &wav_bytes),
    ]);
    let zip_path = dir.path().join("loop-pack.zip");
    fs::write(&zip_path, zip_bytes).unwrap();

    let out_dir = dir.path().join("from-zip");
    let mut opts = ImportOptions::new(&zip_path, &out_dir);
    opts.output_format = OutputFormat::Both;
    // Notice: zero external sample_search_dirs needed!
    let res = import_project(&opts).expect("zip import should succeed");
    assert!(res.report.verified);
    assert_eq!(res.report.summary.samples, 1);

    let loaded = LoadedProject::open(&out_dir).unwrap();
    let engine = Engine::new(None).unwrap();
    let wav_out = dir.path().join("zip-render.wav");
    let rep = engine
        .render_wav_for_project(&loaded, &RenderOptions::new(wav_out))
        .unwrap();
    assert!(rep.files[0].peak_dbfs > -40.0);
}

#[test]
fn pattern_mode_fallback_places_pattern_and_non_empty_dir_requires_force() {
    let dir = tempfile::tempdir().unwrap();
    let flp_path = dir.path().join("pattern-only.flp");
    fs::write(
        &flp_path,
        common::make_full_synthetic_flp("missing-kick.wav", false),
    )
    .unwrap();

    let out_dir = dir.path().join("pat-mode");
    let mut opts = ImportOptions::new(&flp_path, &out_dir);
    opts.output_format = OutputFormat::Snapshot;
    let res = import_project(&opts).unwrap();
    assert_eq!(res.report.summary.pattern_clips, 1);
    assert!(res
        .report
        .diagnostics
        .iter()
        .any(|d| d.code == "IMPORT_PATTERN_MODE_FALLBACK"));

    // Re-running without --force must fail cleanly.
    let err = import_project(&opts).unwrap_err();
    assert_eq!(err.code, codes::INVALID_PROJECT);

    opts.force = true;
    import_project(&opts).expect("--force should allow overwrite");
}

struct MockDawProjectImporter;
impl ProjectImporter for MockDawProjectImporter {
    fn descriptor(&self) -> ImporterDescriptor {
        ImporterDescriptor {
            format_id: "dawproject",
            display_name: "Mock DAWproject",
            extensions: &["dawproject"],
        }
    }
    fn can_import(&self, path: &Path, _header: &[u8]) -> bool {
        path.extension().is_some_and(|e| e == "dawproject")
    }
    fn parse(
        &self,
        _options: &ImportOptions,
        _diagnostics: &mut DiagnosticCollector,
    ) -> Result<oxitone_importers::ir::ImportedProject, oxitone_core::OxitoneError> {
        Ok(oxitone_importers::ir::ImportedProject {
            source_format: "dawproject".into(),
            source_version: Some("1.0".into()),
            name: Some("Mock".into()),
            bpm: 120.0,
            time_signature: (4, 4),
            sample_rate: 48_000,
            seed: 7,
            markers: Vec::new(),
            mixer_buses: Vec::new(),
            channels: Vec::new(),
            patterns: Vec::new(),
            tracks: Vec::new(),
            automation_lanes: Vec::new(),
            embedded_assets: Default::default(),
            source_base_dir: None,
        })
    }
}

#[test]
fn multi_format_registry_supports_registering_additional_importers() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("demo.dawproject");
    fs::write(&src, b"<Project/>").unwrap();

    let mut registry = ImporterRegistry::with_builtin();
    registry.register(Box::new(MockDawProjectImporter));
    assert_eq!(registry.descriptors().len(), 2);

    let out = dir.path().join("mock-out");
    let opts = ImportOptions::new(&src, &out);
    let res = import_project_with_registry(&opts, &registry).unwrap();
    assert_eq!(res.report.source_format, "dawproject");
    assert!(out.join("src/song.ts").is_file());
}

#[test]
fn audioclip_only_flp_renders_audible_offline_wav_via_carrier_channel() {
    use oxitone_importers::flp::event_ids::*;
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("tone.wav"),
        common::make_sine_wav(220.0, 9600),
    )
    .unwrap();

    let mut dt = Vec::new();
    common::push_data(&mut dt, EV_VERSION, b"21.2.3.4004\0");
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&120_000u32.to_le_bytes());
    // Channel 0: AudioClip only (no patterns, no notes)
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&0u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUDIO_CLIP, EV_MIX_SLICE_NUM, 0]);
    common::push_data(&mut dt, EV_DISPLAY_NAME, &common::utf16z("Stem Loop"));
    common::push_data(&mut dt, EV_SAMPLE_FILENAME, &common::utf16z("tone.wav"));
    // Arrangement with a single SampleClip referencing channel 0
    dt.push(EV_NEW_ARRANGEMENT);
    dt.extend_from_slice(&0u16.to_le_bytes());
    let mut item = Vec::new();
    item.extend_from_slice(&0u32.to_le_bytes()); // pos
    item.extend_from_slice(&20480u16.to_le_bytes()); // pat_base
    item.extend_from_slice(&0u16.to_le_bytes()); // channel 0 (< pat_base)
    item.extend_from_slice(&192u32.to_le_bytes()); // length = 2 beats
    item.extend_from_slice(&500i32.to_le_bytes()); // track 1
    item.extend_from_slice(&[0u8; 16]);
    common::push_data(&mut dt, EV_PLAYLIST_ITEMS, &item);

    let flp_path = dir.path().join("audioclip-only.flp");
    fs::write(&flp_path, common::wrap_flp(96, &dt)).unwrap();

    let out_dir = dir.path().join("out");
    let mut opts = ImportOptions::new(&flp_path, &out_dir);
    opts.output_format = OutputFormat::Both;
    let res = import_project(&opts).expect("audioclip import");
    assert!(res.report.verified);
    assert_eq!(res.report.summary.sample_clips, 1);
    assert_eq!(res.report.summary.channels, 1);

    let loaded = LoadedProject::open(&out_dir).unwrap();
    let engine = Engine::new(None).unwrap();
    let rep = engine
        .render_wav_for_project(&loaded, &RenderOptions::new(dir.path().join("ac.wav")))
        .unwrap();
    assert!(
        rep.files[0].peak_dbfs > -40.0,
        "AudioClip-only project must render audibly, got {} dBFS",
        rep.files[0].peak_dbfs
    );
}

#[test]
fn fruity_wrapper_vst3_auto_passthrough_vs_portable_oxp_fallback() {
    use oxitone_importers::flp::event_ids::*;
    let dir = tempfile::tempdir().unwrap();
    let vst3_dir = dir.path().join("vst3");
    fs::create_dir_all(vst3_dir.join("Serum.vst3")).unwrap();
    fs::create_dir_all(vst3_dir.join("OTT.vst3")).unwrap();

    let make_wrapper = |kind: u32, guid: &[u8; 16], name: &[u8]| -> Vec<u8> {
        let mut w = Vec::new();
        w.extend_from_slice(&12u32.to_le_bytes());
        w.extend_from_slice(&50u32.to_le_bytes());
        w.extend_from_slice(&4u64.to_le_bytes());
        w.extend_from_slice(&kind.to_le_bytes());
        w.extend_from_slice(&52u32.to_le_bytes());
        w.extend_from_slice(&16u64.to_le_bytes());
        w.extend_from_slice(guid);
        w.extend_from_slice(&54u32.to_le_bytes());
        w.extend_from_slice(&(name.len() as u64).to_le_bytes());
        w.extend_from_slice(name);
        let mut state = Vec::new();
        state.extend_from_slice(&1u32.to_le_bytes());
        state.extend_from_slice(&3u32.to_le_bytes());
        state.extend_from_slice(&4u64.to_le_bytes());
        state.extend_from_slice(b"COMP");
        w.extend_from_slice(&53u32.to_le_bytes());
        w.extend_from_slice(&(state.len() as u64).to_le_bytes());
        w.extend_from_slice(&state);
        w
    };
    let serum_w = make_wrapper(8, b"XTSVsfsXerum\0\0\0\0", b"Serum");
    let ott_w = make_wrapper(7, b"XTSVottFX000\0\0\0\0", b"OTT");

    let mut dt = Vec::new();
    common::push_data(&mut dt, EV_VERSION, b"25.2.4.4960\0");
    dt.extend_from_slice(&[EV_FL25_META, 0x01, 0x01, 0x00]);
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&128_000u32.to_le_bytes());
    // Two channels using the same Serum VST3 -> registerVst3Plugin must be deduplicated in channels.ts
    for ch in 0u16..2 {
        dt.push(EV_NEW_CHAN);
        dt.extend_from_slice(&ch.to_le_bytes());
        dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_GENERATOR, EV_MIX_SLICE_NUM, 1]);
        common::push_data(
            &mut dt,
            EV_DEF_PLUGIN_NAME,
            &common::utf16z("Fruity Wrapper"),
        );
        common::push_data(&mut dt, EV_PLUGIN_PARAMS, &serum_w);
    }
    // Insert 0 (Master) + Insert 1 with [OTT (slot 0), Fruity Limiter (slot 1)]
    let mut flags = [0u8; 12];
    flags[4..8].copy_from_slice(&0x004Cu32.to_le_bytes());
    common::push_data(&mut dt, EV_INSERT_NAME, &common::utf16z("Master"));
    common::push_data(&mut dt, EV_INSERT_FLAGS, &flags);
    common::push_data(&mut dt, EV_INSERT_ROUTING, &[0u8, 0]);
    common::push_data(&mut dt, EV_INSERT_NAME, &common::utf16z("Lead Bus"));
    common::push_data(&mut dt, EV_INSERT_FLAGS, &flags);
    common::push_data(
        &mut dt,
        EV_DEF_PLUGIN_NAME,
        &common::utf16z("Fruity Wrapper"),
    );
    common::push_data(&mut dt, EV_PLUGIN_PARAMS, &ott_w);
    dt.push(EV_FX_SLOT_NUM);
    dt.extend_from_slice(&0u16.to_le_bytes());
    common::push_data(
        &mut dt,
        EV_DEF_PLUGIN_NAME,
        &common::utf16z("Fruity Limiter"),
    );
    dt.push(EV_FX_SLOT_NUM);
    dt.extend_from_slice(&1u16.to_le_bytes());
    common::push_data(&mut dt, EV_INSERT_ROUTING, &[1u8, 0]);

    dt.push(EV_NEW_PAT);
    dt.extend_from_slice(&1u16.to_le_bytes());
    let mut note = [0u8; 24];
    note[8..12].copy_from_slice(&96u32.to_le_bytes());
    note[12..14].copy_from_slice(&60u16.to_le_bytes());
    note[21] = 110;
    common::push_data(&mut dt, EV_PATTERN_NOTES, &note);

    let flp_path = dir.path().join("serum.flp");
    fs::write(&flp_path, common::wrap_flp(96, &dt)).unwrap();

    // Auto mode with matching local Serum.vst3 + OTT.vst3 bundles
    let out_auto = dir.path().join("out-auto");
    let mut opts = ImportOptions::new(&flp_path, &out_auto);
    opts.output_format = OutputFormat::Both;
    opts.plugin_mode = PluginImportMode::Auto;
    opts.vst3_search_dirs.push(vst3_dir);
    let auto_res = import_project(&opts).expect("auto vst3 import");
    assert!(auto_res.report.verified);
    assert!(auto_res
        .report
        .diagnostics
        .iter()
        .any(|d| d.code == "IMPORT_VST3_PASSTHROUGH"));
    let song_ts = fs::read_to_string(out_auto.join("src/song.ts")).unwrap();
    assert!(song_ts.contains("export async function createProject"));
    assert!(song_ts.contains("await createMix"));
    assert!(song_ts.contains("await createChannels"));
    let ch_ts = fs::read_to_string(out_auto.join("src/channels.ts")).unwrap();
    assert_eq!(ch_ts.matches("await registerVst3Plugin(").count(), 1);
    assert!(ch_ts.contains(
        "readFileSync(new URL(\"../assets/vst3/ch_000_serum.state.bin\", import.meta.url))"
    ));
    assert!(ch_ts.contains("56535458667358736572756D00000000"));
    let mix_ts = fs::read_to_string(out_auto.join("src/mix.ts")).unwrap();
    // OTT VST3 replaces its portable multibandDynamics fallback in-place before Limiter (no doubling!)
    assert!(!mix_ts.contains("multibandDynamics"));
    let vst3_pos = mix_ts.find("vst3Config(vst3Fx1").unwrap();
    let lim_pos = mix_ts.find("effect(\"limiter\"").unwrap();
    assert!(
        vst3_pos < lim_pos,
        "VST3 slot 0 must precede Limiter slot 1"
    );
    let state_bytes = fs::read(out_auto.join("assets/vst3/ch_000_serum.state.bin")).unwrap();
    assert!(state_bytes.starts_with(b"VST3HOST_STATE\0\0"));

    // Snapshot-only mode must NOT emit assets/vst3/*.state.bin
    let out_snap = dir.path().join("out-snap");
    opts.output_dir = out_snap.clone();
    opts.output_format = OutputFormat::Snapshot;
    import_project(&opts).expect("snapshot-only import");
    assert!(!out_snap.join("assets/vst3").exists());

    // PortableOxp mode ignores local bundles and emits sync portable OXP
    let out_oxp = dir.path().join("out-oxp");
    opts.output_dir = out_oxp.clone();
    opts.output_format = OutputFormat::Both;
    opts.plugin_mode = PluginImportMode::PortableOxp;
    let oxp_res = import_project(&opts).expect("portable oxp import");
    assert!(oxp_res
        .report
        .diagnostics
        .iter()
        .any(|d| d.code == "IMPORT_VST3_FALLBACK"));
    let song_oxp = fs::read_to_string(out_oxp.join("src/song.ts")).unwrap();
    assert!(song_oxp.contains("export function createProject(): Project"));
    let mix_oxp = fs::read_to_string(out_oxp.join("src/mix.ts")).unwrap();
    assert!(mix_oxp.contains("effect(\"multibandDynamics\")"));
    assert!(!mix_oxp.contains("registerVst3Plugin"));
}
