use super::*;

#[test]
fn explicit_takes_preserve_the_existing_still_and_gesture_cadence() {
    for (multi, wait, ticks) in [
        (true, true, 900),
        (true, false, 900),
        (false, true, 600),
        (false, false, 150),
    ] {
        let still = Timing::new(None, multi, wait);
        assert_eq!(still.ticks, ticks);
        assert_eq!(still.interval, Duration::from_millis(100));
        assert_eq!(still.start(), 32.);
    }
    let take = Timing::new(range("23..35"), false, false);
    assert_eq!(take.beats, Some(23..35));
    assert_eq!(take.start(), 23.);
    assert!(take.interval < Duration::from_millis(33));
}

#[test]
fn take_boundaries_are_whole_increasing_beats() {
    assert_eq!(range("0..8"), Some(0..8));
    for invalid in [
        "",
        "..1",
        "0",
        "32..",
        "8..2",
        "4..4",
        "0..0",
        "0..8..16",
        "1.2..4",
        "-1..4",
        "0..4294967296",
    ] {
        assert!(range(invalid).is_none(), "{invalid}");
    }
}
