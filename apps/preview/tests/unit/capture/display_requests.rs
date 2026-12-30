use super::*;

#[test]
fn native_layer_and_capture_flush_share_the_paint_clock() {
    let start = Instant::now();
    let t = |ms| start + Duration::from_millis(ms);
    let mut requests = Requests {
        start,
        samples: Vec::new(),
    };
    requests.record(t(2), t(3), t(5), t(6));
    requests.record(t(20), t(21), t(42), t(49));
    requests.record(t(49), t(72), t(73), t(74));
    let mut data = serde_json::json!({});
    requests.append(&mut data);
    assert_eq!(data["requestWakeDelayMs"]["max"], 23.);
    assert_eq!(data["layerCallMs"]["max"], 28.);
    assert_eq!(data["captureFlushMs"]["max"], 7.);
    let slow = data["slowRequests"].as_array().unwrap();
    assert_eq!(slow.len(), 2);
    assert_eq!(slow[0]["startMs"], 21.);
    assert_eq!(slow[0]["displayLayerMs"], 21.);
    assert_eq!(slow[1]["wakeDelayMs"], 23.);
}
