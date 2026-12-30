//! End-to-end binary tests for the native Rust `oxitone` CLI (`crates/cli`).
//! All audio verification uses offline WAV/MIDI export — never opens a system audio device.

use std::fs;
use std::process::Command;

#[path = "fixtures/flp.rs"]
mod flp;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_oxitone"))
}

#[test]
fn audio_and_midi_destinations_cannot_replace_project_archives() {
    for command in ["render", "export-midi"] {
        for input in ["song.ts", "project.json", "song.oxi"] {
            let result = bin().args([command, input, "take.OXI"]).output().unwrap();
            assert!(!result.status.success());
            assert!(String::from_utf8_lossy(&result.stderr).contains(".oxi extension"));
        }
    }
}

#[test]
fn version_help_and_list_formats_succeed() {
    for command in ["render", "export-midi", "doctor", "import", "oxp"] {
        let help = bin()
            .args([command, "--help"])
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(help.status.success());
        assert!(String::from_utf8_lossy(&help.stdout).contains(&format!("oxitone {command}")));
    }
    let ver = bin().arg("--version").output().unwrap();
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).starts_with("oxitone "));

    let list = bin().args(["import", "--list-formats"]).output().unwrap();
    assert!(list.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    let formats = parsed["formats"].as_array().unwrap();
    assert!(formats.iter().any(|f| f["formatId"] == "flp"));
}

#[test]
fn native_cli_imports_zip_renders_wav_and_exports_midi_offline() {
    let dir = tempfile::tempdir().unwrap();
    let zip_path = dir.path().join("smoke.zip");
    fs::write(&zip_path, flp::project_archive()).unwrap();

    let out_proj = dir.path().join("imported");
    let imp = bin()
        .args([
            "import",
            "flp",
            zip_path.to_str().unwrap(),
            "-o",
            out_proj.to_str().unwrap(),
            "--format",
            "both",
            "--plugins",
            "portable-oxp",
        ])
        .output()
        .unwrap();
    assert!(
        imp.status.success(),
        "import stderr: {}",
        String::from_utf8_lossy(&imp.stderr)
    );
    let imp_json: serde_json::Value = serde_json::from_slice(&imp.stdout).unwrap();
    assert_eq!(imp_json["report"]["verified"], true);

    let wav_path = dir.path().join("out.wav");
    let render = bin()
        .args([
            "render",
            out_proj.to_str().unwrap(),
            wav_path.to_str().unwrap(),
            "--bit-depth",
            "16",
        ])
        .output()
        .unwrap();
    assert!(
        render.status.success(),
        "render stderr: {}",
        String::from_utf8_lossy(&render.stderr)
    );
    let wav_bytes = fs::read(&wav_path).unwrap();
    assert!(wav_bytes.len() > 44 && &wav_bytes[..4] == b"RIFF");

    // Portable projects stay data-only even with generated source beside the snapshot.
    let render = || {
        bin()
            .current_dir(&out_proj)
            .args(["render", "--bit-depth", "16"])
            .env("PATH", "")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let mut paths = vec![];
    for child in [render(), render()] {
        let implicit = child.wait_with_output().unwrap();
        assert!(implicit.status.success());
        let report: serde_json::Value = serde_json::from_slice(&implicit.stdout).unwrap();
        let path = out_proj.join(report["files"][0]["path"].as_str().unwrap());
        assert_eq!(fs::read(&path).unwrap(), wav_bytes);
        paths.push(path.file_name().unwrap().to_owned());
    }
    paths.sort();
    assert_eq!(paths, ["song-2.wav", "song.wav"]);

    let stems = bin()
        .current_dir(&out_proj)
        .args(["render", "--stems", "tracks"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(
        stems.status.success(),
        "{}",
        String::from_utf8_lossy(&stems.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&stems.stdout).unwrap();
    for file in report["files"].as_array().unwrap() {
        let path = out_proj.join(file["path"].as_str().unwrap());
        assert!(path.starts_with(out_proj.join("song-stems")) && path.is_file());
    }
    let flac = bin()
        .arg("render")
        .arg(&out_proj)
        .args(["--format", "flac"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(flac.status.success());
    assert_eq!(&fs::read(out_proj.join("song.flac")).unwrap()[..4], b"fLaC");
    let wasm = out_proj.join("song.wasm");
    assert!(!bin()
        .arg("render")
        .arg(&out_proj)
        .arg(&wasm)
        .output()
        .unwrap()
        .status
        .success());
    assert!(!wasm.exists());

    let mid_path = dir.path().join("out.mid");
    let midi = bin()
        .args([
            "export-midi",
            out_proj.to_str().unwrap(),
            mid_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        midi.status.success(),
        "midi stderr: {}",
        String::from_utf8_lossy(&midi.stderr)
    );
    let mid_bytes = fs::read(&mid_path).unwrap();
    assert!(mid_bytes.starts_with(b"MThd"));
}

#[test]
fn native_cli_reports_structured_errors_and_usage_exit_codes() {
    let bad_args = bin().args(["import"]).output().unwrap();
    assert_eq!(bad_args.status.code(), Some(2));

    let missing = bin()
        .args([
            "import",
            "flp",
            "/nonexistent/oxitone-missing.flp",
            "-o",
            "/tmp/oxitone-noop",
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    let err: serde_json::Value = serde_json::from_slice(&missing.stderr).unwrap();
    assert_eq!(err["code"], "AssetUnavailable");
}

#[test]
fn native_cli_doctor_checks_components_project_and_cached_update_notice() {
    let dir = tempfile::tempdir().unwrap();
    let cache_dir = dir.path().join("cache");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(
        cache_dir.join("update-check.json"),
        r#"{"formatVersion":1,"checkedAtMs":1,"latestVersion":"9.9.0"}"#,
    )
    .unwrap();

    let ver = bin()
        .arg("--version")
        .env("OXITONE_CACHE_DIR", &cache_dir)
        .env("OXITONE_FORCE_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stderr).contains("9.9.0"));

    let bad_proj = dir.path().join("future-proj");
    fs::create_dir_all(&bad_proj).unwrap();
    fs::write(
        bad_proj.join("oxitone.json"),
        r#"{"formatVersion":99,"entry":"src/song.ts"}"#,
    )
    .unwrap();

    let doc = bin()
        .args(["doctor", "--project", bad_proj.to_str().unwrap()])
        .env("OXITONE_CACHE_DIR", &cache_dir)
        .env("OXITONE_FORCE_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert_eq!(doc.status.code(), Some(1));
    assert!(
        doc.stderr.is_empty(),
        "doctor JSON command must not pollute output with update banner"
    );
    let parsed: serde_json::Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert_eq!(parsed["protocolVersion"], "1.7");
    assert_eq!(parsed["project"]["ok"], false);
    assert!(parsed["components"]["cli"]["available"] == true);
}
