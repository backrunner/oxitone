mod common;
use common::*;
use oxitone_core::wire::ProjectSnapshot;
use oxitone_render::{
    builtin_registry, inspection::inspect_audio, render_wav, RenderOptions, RenderPoint,
    SampleStore,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn inspect(project: &ProjectSnapshot, path: &Path, mut options: Value) -> Value {
    options["path"] = json!(path);
    let options = serde_json::from_value(options).unwrap();
    inspect_audio(
        project,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &options,
        &[],
    )
    .unwrap()
}

fn artifact(report: &Value, key: &str) -> Vec<u8> {
    fs::read(Path::new(report["directory"].as_str().unwrap()).join(key)).unwrap()
}
fn signal<'a>(report: &'a Value, tap: Value) -> &'a Value {
    report["signals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["tap"] == tap)
        .unwrap()
}
fn shared() -> ProjectSnapshot {
    let mut p = base_snapshot();
    p.channels = vec![channel("chn_a", "mix_a", wavetable_ref(&[]), vec![])];
    p.mixer_channels = vec![mixer_channel("mix_a", vec![], vec![])];
    for (id, pitch, offset) in [("a", 60, 0), ("b", 64, 1)] {
        let track_id = format!("trk_{id}");
        let clip = format!("pcl_{id}");
        let pat = format!("pat_{id}");
        p.tracks.push(track(&track_id, &["chn_a"], &[&clip], &[]));
        p.patterns.push(pattern(
            &pat,
            (2, 1),
            vec![note(pitch, (0, 1), (2, 1), 0.85)],
        ));
        p.pattern_clips
            .push(pattern_clip(&clip, &pat, &track_id, (offset, 1), (2, 1)));
    }
    p
}

#[test]
fn mid_note_crop_matches_unobserved_full_export_and_tracks_have_distinct_provenance() {
    let mut project = shared();
    project.tempo_map.push(oxitone_core::wire::TempoSegment {
        start_beat: beat(3, 4),
        bpm: 160.,
        curve: None,
    });
    let dir = tempfile::tempdir().unwrap();
    let mut export = RenderOptions::new(dir.path().join("full.wav"));
    export.end = Some(RenderPoint::Frames(43_791));
    export.tail_seconds = Some(0.);
    render_wav(
        &project,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &export,
    )
    .unwrap();
    let first = 18_067usize;
    let last = 36_713usize;
    let report = inspect(
        &project,
        dir.path(),
        json!({"start":{"frames":first.to_string()},"end":{"frames":last.to_string()},
        "taps":[{"stage":"master"},{"stage":"instrument","channelId":"chn_a"}],"includeAudio":true}),
    );
    let wav = artifact(&report, "signal-0.wav");
    let full = fs::read(export.path).unwrap();
    assert_eq!(&wav[44..], &full[44 + first * 8..44 + last * 8]);
    assert_eq!(
        report["signals"][0]["pcmSha256"],
        oxitone_samples::sha256_hex(&wav[44..])
    );
    let events = String::from_utf8(artifact(&report, "events.ndjson")).unwrap();
    let events = events
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        events[0],
        json!({"kind":"heldAtStart","frame":first.to_string(),"onFrame":"0",
        "trackId":"trk_a","channelId":"chn_a","pitch":60,"velocity":0.85})
    );
    assert!(events
        .iter()
        .any(|e| e["trackId"] == "trk_b" && e["kind"] == "noteOn"));
    let catalog: Value = serde_json::from_slice(&artifact(&report, "catalog.json")).unwrap();
    let analysis: Value = serde_json::from_slice(&artifact(&report, "analysis.json")).unwrap();
    assert_eq!(analysis["events"], Value::Array(events));
    assert_eq!(analysis["catalog"], catalog);
    assert_eq!(
        analysis["signals"][0]["pcmSha256"],
        report["signals"][0]["pcmSha256"]
    );
    let edges = analysis["columnEdgesFrames"].as_array().unwrap();
    let columns = edges.len() - 1;
    for (i, edge) in edges.iter().enumerate() {
        assert_eq!(
            edge,
            &(first + (i * (last - first)).div_ceil(columns)).to_string()
        );
    }
    let matrix = analysis["signals"][0]["spectrogramDbfs"]
        .as_array()
        .unwrap();
    assert_eq!(matrix.len(), columns);
    assert!(matrix.iter().all(|row| row.as_array().unwrap().len() == 80));
    assert_eq!(
        catalog["channels"][0]["trackIds"],
        json!(["trk_a", "trk_b"])
    );
    let audition = inspect(
        &project,
        dir.path(),
        json!({"selection":{"kind":"audition","trackIds":["trk_a"]},
        "start":{"frames":"18067"},"end":{"frames":"36713"}}),
    );
    assert_eq!(audition["noteOnCount"], 0);
    let group: Value = serde_json::from_slice(&artifact(&audition, "analysis.json")).unwrap();
    assert!(group["signals"][1]["spectrogramDbfs"].is_null());
    assert_eq!(group["signals"][1]["digitalSilence"], false);
    assert_eq!(audition["signals"][0]["digitalSilence"], false);
    assert_ne!(
        audition["signals"][0]["pcmSha256"],
        report["signals"][0]["pcmSha256"]
    );
}

#[test]
fn a_routed_sample_has_separate_source_channel_bus_and_master_send() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = base_snapshot();
    p.samples.push(sample_asset(
        dir.path(),
        "smp_a",
        &burst_train(15_000, 1500),
        (1, 1),
    ));
    p.tracks.push(track("trk_a", &["chn_a"], &[], &["scl_a"]));
    p.sample_clips
        .push(sample_clip("scl_a", "smp_a", "trk_a", Some((1, 1))));
    p.channels
        .push(channel("chn_a", "mix_a", wavetable_ref(&[]), vec![]));
    p.channels[0].level = 0.3;
    let mut bus = mixer_channel("mix_a", vec![], vec![send("mix_b", 1., false)]);
    bus.master_send_ratio = Some(0.);
    p.mixer_channels = vec![bus, mixer_channel("mix_b", vec![], vec![])];
    let taps = json!([{"stage":"master"},{"stage":"clip","clipId":"scl_a"},{"stage":"instrument","channelId":"chn_a","port":0},
        {"stage":"postInserts","channelId":"chn_a"},{"stage":"postFader","channelId":"chn_a"},
        {"stage":"bus","busId":"mix_a"},{"stage":"masterSend","busId":"mix_a"},{"stage":"masterSend","busId":"mix_b"}]);
    let r = inspect(&p, dir.path(), json!({"taps":taps,"end":{"frames":"7999"}}));
    for (i, silent) in [false, false, true, false, false, false, true, false]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            signal(&r, taps[i].clone())["digitalSilence"],
            silent,
            "tap {i}"
        );
    }
    assert!(
        r["signals"][3]["rmsDbfs"].as_f64().unwrap()
            > r["signals"][4]["rmsDbfs"].as_f64().unwrap() + 9.
    );
    assert_eq!(r["noteOnCount"], 0);
    let measured: Value = serde_json::from_slice(&artifact(&r, "measurements.json")).unwrap();
    assert_eq!(measured["trackActivity"][0]["columns"][0], 255);
    let analysis: Value = serde_json::from_slice(&artifact(&r, "analysis.json")).unwrap();
    assert_eq!(analysis["events"], json!([]));
    assert_eq!(analysis["catalog"]["sampleClips"][0]["sampleId"], "smp_a");
    assert_eq!(analysis["trackActivity"], measured["trackActivity"]);
    let silent = signal(&analysis, taps[2].clone());
    for row in silent["spectrogramDbfs"].as_array().unwrap() {
        assert_eq!(row.as_array().unwrap(), &vec![Value::Null; 80]);
    }
}

#[test]
fn compare_without_a_pure_sidechain_source_measures_its_effect_on_other_audio() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = shared();
    p.channels
        .push(channel("chn_b", "mix_b", wavetable_ref(&[]), vec![]));
    p.tracks[1].channel_ids = vec!["chn_b".into()];
    p.pattern_clips[1].start_beat = beat(0, 1);
    p.mixer_channels[0].master_send_ratio = Some(0.);
    p.mixer_channels[0].sends.push(send("mix_b", 1., true));
    let mut limiter = effect_ref(
        "oxitone.limiter",
        &[
            ("ceilingDb", -12.),
            ("releaseMs", 40.),
            ("sidechainGainDb", 6.),
        ],
    );
    limiter.instance_id = Some("fx_limiter".into());
    p.mixer_channels
        .push(mixer_channel("mix_b", vec![limiter], vec![]));
    let options = json!({"selection":{"kind":"compareWithout","trackIds":["trk_a"]},"end":{"frames":"9001"},
        "taps":[{"stage":"masterSend","busId":"mix_a"}]});
    let report = inspect(&p, dir.path(), options);
    assert_eq!(report["baselineRepeat"]["identical"], true);
    assert_eq!(
        signal(&report, json!({"stage":"masterSend","busId":"mix_a"}))["digitalSilence"],
        true
    );
    assert_eq!(
        signal(&report, json!({"stage":"difference"}))["digitalSilence"],
        false
    );
    let bypass = inspect(
        &p,
        dir.path(),
        json!({"selection":{"kind":"compareBypass","instanceId":"fx_limiter"},"end":{"frames":"9001"}}),
    );
    assert_eq!(
        signal(&bypass, json!({"stage":"bypassed"}))["digitalSilence"],
        false
    );
    assert_eq!(
        signal(&bypass, json!({"stage":"difference"}))["digitalSilence"],
        false
    );
}
