//! `render --track` takes a track name or ID and writes one file.
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn beat(numerator: u32) -> Value {
    json!({ "numerator": numerator, "denominator": 1 })
}

/// Three one-note tracks. Two of them share a name.
fn song(path: &Path) {
    let names = ["Bass", "Lead", "Lead"];
    let of = |make: &dyn Fn(usize) -> Value| (0..names.len()).map(make).collect::<Vec<_>>();
    let snapshot = json!({
        "protocolVersion": "1.0", "id": "prj_cli", "revision": "1", "seed": 1,
        "sampleRate": 48_000, "blockSize": 128,
        "tempoMap": [{ "startBeat": beat(0), "bpm": 120, "curve": "step" }],
        "timeSignatureMap": [{ "startBar": 1, "numerator": 4, "denominator": 4 }],
        "markers": [], "samples": [], "sampleClips": [], "mixerChannels": [], "automation": [],
        "channels": of(&|i| json!({
            "id": format!("chn_{i}"),
            "instrument": {
                "pluginId": "oxitone.wavetable", "pluginVersion": "1.0.0", "parameters": {}
            },
            "effectChain": [], "mixerChannelId": "mix_master", "level": 1, "pan": 0
        })),
        "patterns": of(&|i| json!({
            "id": format!("pat_{i}"), "lengthBeats": beat(4),
            "notes": [{
                "id": format!("not_{i}"), "pitch": 48 + i * 12, "start": beat(0),
                "duration": beat(1), "velocity": 0.8
            }]
        })),
        "patternClips": of(&|i| json!({
            "id": format!("pcl_{i}"), "patternId": format!("pat_{i}"),
            "trackId": format!("trk_{i}"), "startBeat": beat(0)
        })),
        "tracks": of(&|i| json!({
            "id": format!("trk_{i}"), "name": names[i], "channelIds": [format!("chn_{i}")],
            "patternClipIds": [format!("pcl_{i}")], "sampleClipIds": []
        })),
    });
    fs::write(path, snapshot.to_string()).unwrap();
}

fn render(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxitone"))
        .current_dir(dir)
        .args(["render", "song.json"])
        .args(args)
        .output()
        .unwrap()
}

fn file(output: &Output) -> Value {
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["files"].as_array().unwrap().len(), 1);
    report["files"][0].clone()
}

fn failure(output: &Output) -> String {
    assert!(!output.status.success());
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_name_or_an_id_selects_one_track() {
    let dir = tempfile::tempdir().unwrap();
    song(&dir.path().join("song.json"));

    let named = file(&render(dir.path(), &["--track", "Bass"]));
    assert_eq!(named["stem"], "trk_0");
    assert!(named["path"].as_str().unwrap().ends_with("song-Bass.wav"));
    assert!(named["peakDbfs"].as_f64().unwrap() > -60.0);
    // Default outputs are numbered, never replaced.
    let again = file(&render(dir.path(), &["--track", "Bass"]));
    assert!(again["path"].as_str().unwrap().ends_with("song-Bass-2.wav"));

    let by_id = ["lead.flac", "--track", "trk_2", "--tap", "master"];
    let by_id = file(&render(dir.path(), &by_id));
    assert_eq!(by_id["stem"], "trk_2");
    assert!(dir.path().join("lead.flac").is_file());
}

#[test]
fn unclear_requests_name_the_choices_and_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    song(&dir.path().join("song.json"));
    let run = |args: &[&str]| failure(&render(dir.path(), args));

    let shared = run(&["--track", "Lead"]);
    assert!(shared.contains("trk_1, trk_2"), "{shared}");
    let unknown = run(&["--track", "Drums"]);
    assert!(unknown.contains("Bass (trk_0)"), "{unknown}");
    assert!(run(&["--track", "Bass", "--stems", "tracks"]).contains("--stems"));
    assert!(run(&["--tap", "master"]).contains("--tap needs --track"));
    assert!(run(&["--track", "Bass", "--tap", "bus"]).contains("mixer-input|master"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
