//! End-to-end binary tests for the native Rust `oxitone` CLI (`crates/cli`).
//! All audio verification uses offline WAV/MIDI export — never opens a system audio device.

use std::fs;
use std::io::Write;
use std::process::Command;

use crc32fast::Hasher as Crc32;
use flate2::write::DeflateEncoder;
use flate2::Compression;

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

fn push_varint(buf: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut b = (n & 0x7F) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        buf.push(b);
        if n == 0 {
            break;
        }
    }
}

fn push_data(buf: &mut Vec<u8>, id: u8, payload: &[u8]) {
    buf.push(id);
    push_varint(buf, payload.len());
    buf.extend_from_slice(payload);
}

fn minimal_flp_bytes() -> Vec<u8> {
    let mut dt = Vec::new();
    push_data(&mut dt, 199, b"21.0.0\0");
    let title: Vec<u8> = "CLI Smoke\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    push_data(&mut dt, 194, &title);
    dt.push(156);
    dt.extend_from_slice(&120_000u32.to_le_bytes());

    // Channel 0: synth
    dt.push(64);
    dt.extend_from_slice(&0u16.to_le_bytes());
    dt.extend_from_slice(&[21, 2]);
    // Pattern 1 with 1 note (C5, beat 0, 1 beat)
    dt.push(65);
    dt.extend_from_slice(&1u16.to_le_bytes());
    let mut note = Vec::new();
    note.extend_from_slice(&0u32.to_le_bytes());
    note.extend_from_slice(&0u16.to_le_bytes());
    note.extend_from_slice(&0u16.to_le_bytes());
    note.extend_from_slice(&96u32.to_le_bytes());
    note.extend_from_slice(&60u16.to_le_bytes());
    note.extend_from_slice(&0u16.to_le_bytes());
    note.extend_from_slice(&[120, 0, 64, 0, 64, 110, 128, 128]);
    push_data(&mut dt, 224, &note);

    let mut out = Vec::new();
    out.extend_from_slice(b"FLhd");
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&96u16.to_le_bytes());
    out.extend_from_slice(b"FLdt");
    out.extend_from_slice(&(dt.len() as u32).to_le_bytes());
    out.extend_from_slice(&dt);
    out
}

fn zip_single(name: &str, data: &[u8]) -> Vec<u8> {
    let mut crc = Crc32::new();
    crc.update(data);
    let crc_val = crc.finalize();
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data).unwrap();
    let comp = enc.finish().unwrap();
    let nb = name.as_bytes();

    let mut out = Vec::new();
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&crc_val.to_le_bytes());
    out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(nb);
    out.extend_from_slice(&comp);

    let cd_offset = out.len() as u32;
    let mut cd = Vec::new();
    cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    cd.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes());
    cd.extend_from_slice(&20u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&8u16.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(&crc_val.to_le_bytes());
    cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
    cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&(0o100_644u32 << 16).to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(nb);
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);

    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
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
    fs::write(&zip_path, zip_single("smoke.flp", &minimal_flp_bytes())).unwrap();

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
