mod common;

use std::os::unix::fs::symlink;

use oxitone::{
    codes, encode_project_snapshot,
    wire::{SampleClipSpec, SampleFormat, SampleRef, TrackSpec},
    Beat, LoadedProject, ProjectSnapshot, RenderOptions,
};
use sha2::{Digest, Sha256};

fn minimal_wav_bytes() -> Vec<u8> {
    let samples = [0.25f32, -0.25, 0.5, -0.5];
    let data_bytes = (samples.len() * 4) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn write_portable_project(dir: &std::path::Path, snap: &ProjectSnapshot, format_ver: &str) {
    let mut value: serde_json::Value =
        serde_json::from_str(&encode_project_snapshot(snap).unwrap()).unwrap();
    let obj = value.as_object_mut().unwrap();
    obj.insert("formatVersion".into(), format_ver.into());
    obj.insert("projectId".into(), snap.id.clone().into());
    std::fs::write(
        dir.join("oxitone.project.json"),
        serde_json::to_string_pretty(&value).unwrap(),
    )
    .unwrap();
}

#[test]
fn portable_project_loads_verifies_assets_and_renders() {
    let dir = common::temp_dir("portable-ok");
    let assets_dir = dir.join("assets");
    std::fs::create_dir_all(&assets_dir).unwrap();
    let wav = minimal_wav_bytes();
    let sha = oxitone_core::digest::sha256_text(Sha256::digest(&wav));
    let rel = format!("assets/{sha}.wav");
    std::fs::write(dir.join(&rel), &wav).unwrap();

    let mut snap = common::base_snapshot();
    snap.samples.push(SampleRef {
        id: "smp_a".into(),
        asset_uri: rel,
        sha256: sha,
        format: SampleFormat::Wav,
        sample_rate: 48_000,
        channels: 1,
        frames: 4,
        edits: None,
        musical_length_beats: None,
        provenance: None,
    });
    snap.sample_clips.push(SampleClipSpec {
        id: "scl_a".into(),
        sample_id: "smp_a".into(),
        track_id: "trk_a".into(),
        start_beat: Beat::ZERO,
        duration_beats: None,
        source_offset_beats: None,
        gain: None,
        pan: None,
        rate: None,
        loop_spec: None,
        tempo_sync: None,
        stretch_algorithm: None,
        enabled: None,
    });
    snap.tracks.push(TrackSpec {
        id: "trk_a".into(),
        name: None,
        channel_ids: vec![],
        tempo: None,
        pattern_clip_ids: vec![],
        sample_clip_ids: vec!["scl_a".into()],
        enabled: None,
        mute: None,
        solo: None,
        midi_channel: None,
    });
    write_portable_project(&dir, &snap, "1.0");

    let loaded_dir = LoadedProject::open(&dir).unwrap();
    let loaded_manifest = LoadedProject::open(dir.join("oxitone.project.json")).unwrap();
    assert_eq!(loaded_dir.snapshot.id, "prj_rust_host");
    assert_eq!(loaded_dir, loaded_manifest);

    let mut engine = common::simulated_engine();
    engine.compile_project(&loaded_dir).unwrap();
    let out = dir.join("out.wav");
    let report = engine
        .render_wav_for_project(&loaded_dir, &RenderOptions::new(&out))
        .unwrap();
    assert_eq!(report.files.len(), 1);
    assert!(out.is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn portable_project_rejects_bad_versions_hashes_and_symlinks() {
    let dir = common::temp_dir("portable-bad");
    let assets_dir = dir.join("assets");
    std::fs::create_dir_all(&assets_dir).unwrap();
    let wav = minimal_wav_bytes();
    let sha = oxitone_core::digest::sha256_text(Sha256::digest(&wav));
    let outside = dir.join("outside.wav");
    std::fs::write(&outside, &wav).unwrap();

    let mut snap = common::base_snapshot();
    snap.samples.push(SampleRef {
        id: "smp_a".into(),
        asset_uri: "assets/link.wav".into(),
        sha256: sha,
        format: SampleFormat::Wav,
        sample_rate: 48_000,
        channels: 1,
        frames: 4,
        edits: None,
        musical_length_beats: None,
        provenance: None,
    });
    symlink(&outside, assets_dir.join("link.wav")).unwrap();
    write_portable_project(&dir, &snap, "1.0");
    assert_eq!(
        LoadedProject::open(&dir).unwrap_err().code,
        codes::INVALID_PROJECT
    );

    // Parent traversal rejected.
    snap.samples[0].asset_uri = "../outside.wav".into();
    write_portable_project(&dir, &snap, "1.0");
    assert_eq!(
        LoadedProject::open(&dir).unwrap_err().code,
        codes::INVALID_PROJECT
    );

    // Current directory and directory-target URIs rejected as invalid project paths.
    for dir_uri in [".", "./.", "assets"] {
        snap.samples[0].asset_uri = dir_uri.into();
        write_portable_project(&dir, &snap, "1.0");
        assert_eq!(
            LoadedProject::open(&dir).unwrap_err().code,
            codes::INVALID_PROJECT
        );
    }

    // Hash mismatch rejected.
    let real_asset = assets_dir.join("real.wav");
    std::fs::write(&real_asset, b"not-the-right-bytes").unwrap();
    snap.samples[0].asset_uri = "assets/real.wav".into();
    write_portable_project(&dir, &snap, "1.0");
    assert_eq!(
        LoadedProject::open(&dir).unwrap_err().code,
        codes::ASSET_UNAVAILABLE
    );

    // Unsupported formatVersion rejected.
    write_portable_project(&dir, &snap, "99.0");
    assert_eq!(
        LoadedProject::open(&dir).unwrap_err().code,
        codes::PROTOCOL_VERSION_UNSUPPORTED
    );

    let _ = std::fs::remove_dir_all(&dir);
}
