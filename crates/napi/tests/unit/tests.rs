use oxitone::wire::{SampleClipSpec, SampleFormat, SampleRef, TrackSpec};
use oxitone::Beat;
use serde_json::Value;

use super::tests_common::{
    base_snapshot, engine, error_code, out_dir, playable_snapshot, snapshot_json,
};
use super::{compile, dispose, enqueue_transport, export_midi, render_wav_command, set_parameter};

#[test]
fn compile_stores_graph_and_transport_advances() {
    let id = engine();
    let snapshot = snapshot_json(&playable_snapshot());

    let early = enqueue_transport(
        id.clone(),
        r#"{"type":"transport","command":"play"}"#.into(),
    );
    assert_eq!(error_code(early), "InvalidProject");

    compile(id.clone(), snapshot).unwrap();

    let playing: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"play"}"#.into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(playing["state"], "playing");
    assert_eq!(playing["cursor"], "0");

    // 120 BPM at 48 kHz: one beat is 24000 frames.
    let sought: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"seek","beat":{"numerator":2,"denominator":1}}"#
                .into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(sought["cursor"], "48000");

    let paused: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"pause"}"#.into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(paused["state"], "paused");
    assert_eq!(paused["cursor"], "48000");

    let stopped: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"stop"}"#.into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(stopped["state"], "stopped");
    assert_eq!(stopped["cursor"], "0");

    dispose(id).unwrap();
}

#[test]
fn transport_command_validation() {
    let id = engine();
    compile(id.clone(), snapshot_json(&playable_snapshot())).unwrap();

    let both = enqueue_transport(
        id.clone(),
        r#"{"type":"transport","command":"seek","frame":"0","beat":{"numerator":1,"denominator":1}}"#
            .into(),
    );
    assert_eq!(error_code(both), "InvalidProject");

    let no_position = enqueue_transport(
        id.clone(),
        r#"{"type":"transport","command":"seek"}"#.into(),
    );
    assert_eq!(error_code(no_position), "InvalidProject");

    let wrong_type = enqueue_transport(
        id.clone(),
        r#"{"type":"setParameter","entityId":"chn_a","parameterId":"level","value":1}"#.into(),
    );
    assert_eq!(error_code(wrong_type), "InvalidProject");

    dispose(id).unwrap();
}

#[test]
fn set_parameter_paths() {
    let id = engine();
    let before = set_parameter(id.clone(), "chn_a".into(), "level".into(), 0.5, None);
    let err = before.expect_err("setParameter before compile must fail");
    let wire: Value = serde_json::from_str(&err.reason).unwrap();
    assert_eq!(wire["code"], "InvalidProject");

    compile(id.clone(), snapshot_json(&playable_snapshot())).unwrap();

    set_parameter(id.clone(), "chn_a".into(), "level".into(), 0.5, None).unwrap();
    set_parameter(
        id.clone(),
        "chn_a".into(),
        "level".into(),
        0.5,
        Some("48000".into()),
    )
    .unwrap();

    let unknown = set_parameter(id.clone(), "chn_ghost".into(), "level".into(), 0.5, None);
    let err = unknown.expect_err("unknown entity must fail");
    let wire: Value = serde_json::from_str(&err.reason).unwrap();
    assert_eq!(wire["code"], "AutomationTargetInvalid");

    let bad_frame = set_parameter(
        id.clone(),
        "chn_a".into(),
        "level".into(),
        0.5,
        Some("-1".into()),
    );
    let err = bad_frame.expect_err("bad atFrame must fail");
    let wire: Value = serde_json::from_str(&err.reason).unwrap();
    assert_eq!(wire["code"], "InvalidProject");

    let out_of_range = set_parameter(id.clone(), "chn_a".into(), "level".into(), 3.0, None);
    let err = out_of_range.expect_err("out-of-range value must fail");
    let wire: Value = serde_json::from_str(&err.reason).unwrap();
    assert_eq!(wire["code"], "AutomationRange");

    dispose(id).unwrap();
}

#[test]
fn render_wav_produces_report_and_float32_stereo_file() {
    let id = engine();
    compile(id.clone(), snapshot_json(&playable_snapshot())).unwrap();
    let dir = out_dir("render");
    let path = dir.join("out.wav");
    let options = serde_json::json!({ "path": path.display().to_string() }).to_string();

    let report: Value = serde_json::from_str(
        &render_wav_command(
            id.clone(),
            snapshot_json(&playable_snapshot()),
            options.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let file = &report["files"][0];
    assert_eq!(file["path"], path.display().to_string());
    assert!(file["durationSeconds"].as_f64().unwrap() > 1.9);
    assert!(file["peakDbfs"].as_f64().unwrap() > -30.0);
    assert!(file["truePeakDbfs"].as_f64().is_some());
    assert!(file["integratedLufs"].as_f64().is_some());
    assert!(report["graphLatencyFrames"].as_str().is_some());

    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    let audio_format = u16::from_le_bytes([bytes[20], bytes[21]]);
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
    let sample_rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    assert_eq!(audio_format, 3, "float32 WAV");
    assert_eq!(channels, 2);
    assert_eq!(sample_rate, 48_000);

    let path2 = dir.join("out2.wav");
    let options2 = serde_json::json!({ "path": path2.display().to_string() }).to_string();
    render_wav_command(id.clone(), snapshot_json(&playable_snapshot()), options2).unwrap();
    assert_eq!(bytes, std::fs::read(&path2).unwrap());

    dispose(id).unwrap();
}

#[test]
fn render_wav_missing_asset_is_asset_unavailable() {
    let id = engine();
    let mut snapshot = base_snapshot();
    snapshot.samples.push(SampleRef {
        id: "smp_a".into(),
        asset_uri: "/nonexistent/oxitone-missing.wav".into(),
        sha256: "00".repeat(32),
        format: SampleFormat::Wav,
        sample_rate: 48_000,
        channels: 1,
        frames: 128,
        edits: None,
        musical_length_beats: None,
        provenance: None,
    });
    snapshot.sample_clips.push(SampleClipSpec {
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
    snapshot.tracks.push(TrackSpec {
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

    let dir = out_dir("missing-asset");
    let options =
        serde_json::json!({ "path": dir.join("x.wav").display().to_string() }).to_string();
    let result = render_wav_command(id.clone(), snapshot_json(&snapshot), options);
    assert_eq!(error_code(result), "AssetUnavailable");
    dispose(id).unwrap();
}

#[test]
fn export_midi_still_round_trips() {
    let id = engine();
    let report: Value = serde_json::from_str(
        &export_midi(id.clone(), snapshot_json(&playable_snapshot()), None).unwrap(),
    )
    .unwrap();
    assert!(report["bytesBase64"].as_str().is_some());
    assert!(report["diagnostics"]["noteTrackCount"].as_u64().unwrap() >= 1);
    dispose(id).unwrap();
}
