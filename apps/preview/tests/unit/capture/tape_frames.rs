use super::*;

#[test]
fn repeated_draws_do_not_hide_gaps_in_motion_or_time_outside_the_sample() {
    let t = Instant::now();
    let mut frames = Frames::new(t, Mode::Display);
    let ms = |n| t + WARMUP + Duration::from_millis(n);
    frames.record(t, 1., true, 9999.);
    frames.record(ms(10), 2., true, 5.);
    frames.record(ms(20), 2., true, 7.);
    frames.record(ms(40), 2., false, 4.);
    frames.record(ms(50), 3., true, 8.);
    frames.record(ms(1050), 4., true, 3.);
    frames.record(ms(1060), 4., true, 6.);
    let report = frames.report(ms(1080));
    assert_eq!(report["observedMs"], 1080.);
    assert_eq!(report["untilFirstPaintMs"], 10.);
    assert_eq!(report["sinceLastPoseMs"], 30.);
    assert_eq!(report["activeWindowPaints"], 5);
    assert_eq!(report["repeatedPaints"], 3);
    assert_eq!(report["paintIntervalMs"]["count"], 5);
    assert_eq!(report["paintIntervalMs"]["p50"], 10.);
    assert_eq!(report["poseIntervalMs"]["p50"], 40.);
    assert_eq!(report["poseIntervalMs"]["max"], 1000.);
    assert_eq!(report["deckPaintUs"]["max"], 8.);
    assert_eq!(report["forcedRedraw"], false);
    assert_eq!(report["poseIntervalsOver50Ms"], 1);
}

#[test]
fn passive_motion_observes_unfocused_window_without_requesting_paints() {
    let t = Instant::now();
    let mut frames = Frames::new(t, Mode::Passive);
    let ms = |n| t + WARMUP + Duration::from_millis(n);
    for (at, phase) in [(5, 1.), (55, 2.), (95, 2.), (106, 3.)] {
        frames.record(ms(at), phase, false, 12.);
    }
    let report = frames.report(ms(130));
    assert_eq!(report["passive"], true);
    assert_eq!(report["forcedRedraw"], false);
    assert_eq!(report["inactiveLimitRemovedForProbe"], true);
    assert_eq!(report["activeWindowPaints"], 0);
    assert_eq!(report["poseIntervalsOver50Ms"], 1);
    assert_eq!(report["repeatedPaints"], 1);
    assert_eq!(report["poseGaps"], serde_json::json!([[106., 51.]]));
}

#[test]
fn polling_separates_scheduler_delays_from_layer_work_on_the_pose_clock() {
    let mut polls = poll::Polls::default();
    let t = Instant::now();
    let ms = |n| t + Duration::from_millis(n);
    let start = ms(20);
    polls.record(start, t, ms(2), None, ms(3));
    polls.record(start, ms(5), ms(10), Some((ms(12), ms(28))), ms(30));
    polls.record(start, ms(32), ms(50), None, ms(51));
    polls.record(start, ms(63), ms(64), Some((ms(66), ms(1066))), ms(1070));
    let report = polls.report();
    assert_eq!(report["wakeDelayMs"]["count"], 3);
    assert_eq!(report["wakeDelayMs"]["max"], 18.);
    assert_eq!(report["prepareMs"]["max"], 2.);
    assert_eq!(report["displayLayerMs"]["count"], 2);
    assert_eq!(report["displayLayerMs"]["p50"], 8.);
    assert_eq!(report["displayLayerMs"]["max"], 1000.);
    assert_eq!(report["flushMs"]["max"], 4.);
    assert_eq!(report["slow"].as_array().unwrap().len(), 2);
    assert_eq!(report["slow"][0]["wakeAtMs"], 30.);
    assert!(report["slow"][0]["displayLayerMs"].is_null());
    assert_eq!(report["slow"][1]["wakeAtMs"], 44.);
}

#[test]
fn a_missing_display_link_has_no_motion_rate() {
    let t = Instant::now();
    let frames = Frames::new(t, Mode::Forced);
    let report = frames.report(t + WARMUP + Duration::from_secs(2));
    assert_eq!(report["observedMs"], 2000.);
    assert_eq!(report["untilFirstPaintMs"], 2000.);
    assert_eq!(report["sinceLastPoseMs"], 2000.);
    assert!(report["distinctPosesPerSecond"].is_null());
    assert!(report["poseIntervalMs"]["max"].is_null());
    assert_eq!(report["forcedRedraw"], true);
}
