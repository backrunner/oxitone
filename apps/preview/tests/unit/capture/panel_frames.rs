use super::*;
use std::time::Duration;

#[cfg(target_os = "macos")]
#[test]
fn passive_samples_use_the_display_link_and_keep_the_requested_cadence_unset() {
    for (mode, hz, uncapped) in [
        (Cadence::Display, None, false),
        (Cadence::Passive, None, true),
        (Cadence::Forced, Some(60), false),
        (Cadence::Stress, Some(120), true),
    ] {
        assert_eq!(mode.requested_hz(), hz);
        assert_eq!(mode.uncapped(), uncapped);
    }
}

#[test]
fn no_marker_outside_a_probe() {
    assert!(begin_render(0).is_none());
}

#[test]
fn only_paints_with_new_input_finish_a_response() {
    let origin = Instant::now();
    let t = |ms| origin + Duration::from_millis(ms);
    let mut state = Probe::new(t(2));
    state.pending = Some((31, t(3)));
    state.painted(
        Frame {
            at: t(1),
            stamp: 30,
        },
        t(4),
        true,
    );
    state.painted(
        Frame {
            at: t(5),
            stamp: 31,
        },
        t(6),
        false,
    );
    state.painted(
        Frame {
            at: t(9),
            stamp: 33,
        },
        t(11),
        true,
    );
    state.painted(
        Frame {
            at: t(12),
            stamp: 34,
        },
        t(13),
        true,
    );
    let result = state.report(t(15));
    assert_eq!(result["renderMs"]["count"], 3);
    assert_eq!(result["renderMs"]["max"], 2.);
    assert_eq!(result["activePaints"], 2);
    assert_eq!(result["intervalMs"]["max"], 5.);
    assert_eq!(result["inputToPaintMs"]["count"], 1);
    assert_eq!(result["inputToPaintMs"]["p95"], 8.);
    assert_eq!(result["tailMs"], 2.);
    assert_eq!(result["firstMs"], 4.);
    assert!(result["gapsOver50Ms"].as_array().unwrap().is_empty());
}

#[test]
fn long_gaps_separate_waiting_from_actual_paint() {
    let origin = Instant::now();
    let t = |ms| origin + Duration::from_millis(ms);
    let mut state = Probe::new(t(0));
    state.pending = Some((0, t(7)));
    state.painted(
        Frame {
            at: t(73),
            stamp: 1,
        },
        t(75),
        false,
    );
    let result = state.report(t(78));
    let gap = &result["gapsOver50Ms"][0];
    assert_eq!(gap["renderMs"], 2.);
    assert_eq!(gap["gapMs"], 75.);
    assert_eq!(gap["queuedMs"], 68.);
    assert_eq!(gap["active"], false);
}
