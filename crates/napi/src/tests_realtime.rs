use serde_json::Value;

use super::tests_common::{engine, playable_snapshot, snapshot_json};
use super::{
    compile, dispose, enqueue_transport, get_diagnostics, get_output_latency, list_output_devices,
    set_parameter,
};

#[test]
fn device_commands_report_real_devices() {
    let devices: Value = serde_json::from_str(&list_output_devices().unwrap()).unwrap();
    let devices = devices.as_array().unwrap();
    assert!(!devices.is_empty(), "this machine has an output device");
    let default = devices
        .iter()
        .find(|d| d["isDefault"].as_bool() == Some(true))
        .expect("a default output device exists");
    assert!(default["id"].as_str().unwrap().len() > 1);
    assert!(default["nominalSampleRates"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r.as_u64() == Some(48_000)));
    assert_eq!(default["bufferFrameSizeRange"].as_array().unwrap().len(), 2);

    let err = get_output_latency("eng_missing".into()).expect_err("unknown engine");
    let wire: Value = serde_json::from_str(&err.reason).unwrap();
    assert_eq!(wire["code"], "InvalidProject");
    let id = engine();
    let err = get_output_latency(id.clone()).expect_err("no session before play");
    let wire: Value = serde_json::from_str(&err.reason).unwrap();
    assert_eq!(wire["code"], "DeviceUnavailable");
    dispose(id).unwrap();
}

#[test]
fn play_starts_simulated_output_and_reports_latency() {
    let id = engine();
    compile(id.clone(), snapshot_json(&playable_snapshot())).unwrap();

    let playing: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"play"}"#.into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(playing["state"], "playing");

    let latency: Value = serde_json::from_str(&get_output_latency(id.clone()).unwrap()).unwrap();
    let frames: u64 = latency["frames"].as_str().unwrap().parse().unwrap();
    assert!(frames > 0);
    assert_eq!(
        frames,
        latency["breakdown"]["ring"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            + latency["breakdown"]["resampler"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
            + latency["breakdown"]["deviceBuffer"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
            + latency["breakdown"]["safetyOffset"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
            + latency["breakdown"]["deviceLatency"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let diagnostics = loop {
        let diagnostics: Value =
            serde_json::from_str(&get_diagnostics(id.clone()).unwrap()).unwrap();
        if diagnostics["blocks"].as_u64().unwrap() > 0 || std::time::Instant::now() >= deadline {
            break diagnostics;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(diagnostics["blocks"].as_u64().unwrap() > 0);
    assert_eq!(diagnostics["xruns"].as_u64().unwrap(), 0);
    assert!(diagnostics["engineLoad"].as_f64().unwrap() >= 0.0);

    let paused: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"pause"}"#.into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(paused["state"], "paused");

    let sought: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"seek","beat":{"numerator":1,"denominator":1}}"#
                .into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(sought["cursor"], "24000");

    set_parameter(id.clone(), "chn_a".into(), "level".into(), 0.5, None).unwrap();

    let stopped: Value = serde_json::from_str(
        &enqueue_transport(
            id.clone(),
            r#"{"type":"transport","command":"stop"}"#.into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(stopped["state"], "stopped");
    dispose(id).unwrap();
}
