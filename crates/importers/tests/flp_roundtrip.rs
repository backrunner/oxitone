//! End-to-end offline integration tests for FLP/.zip import, portable loading, deterministic
//! offline WAV rendering, and multi-format registry extensibility. Never opens an audio device.

mod common;

use std::fs;
use std::path::Path;

use oxitone::{Engine, LoadedProject, RenderOptions};
use oxitone_core::codes;
use oxitone_importers::{
    import_project, import_project_with_registry, DiagnosticCollector, ImportOptions,
    ImporterDescriptor, ImporterRegistry, OutputFormat, ProjectImporter,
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
    assert_eq!(res.report.summary.channels, 2);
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

    // Emitted TS must never leak entity IDs or UUID decorators.
    let song_ts = fs::read_to_string(out_dir.join("src/song.ts")).unwrap();
    assert!(!song_ts.contains("prj_imported"));
    assert!(song_ts.contains("project.setTempo(124)"));

    let mix_ts = fs::read_to_string(out_dir.join("src/mix.ts")).unwrap();
    assert!(mix_ts.contains("sidechain: true"));
    assert!(mix_ts.contains("ratio: 1"));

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
