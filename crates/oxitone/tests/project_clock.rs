//! Timing queries against the Project's effective clock.

mod common;

use oxitone::{project_clock, resolve_beat_duration};
use oxitone_core::wire::ProjectSnapshot;
use oxitone_core::Beat;

fn project_at(bpm: f64) -> ProjectSnapshot {
    let mut snapshot = common::playable_snapshot("oxitone.wavetable", "1.0.0");
    snapshot.tempo_map[0].bpm = bpm;
    snapshot
}

#[track_caller]
fn close(actual: Beat, expected: f64) {
    let actual = actual.to_f64();
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

/// The end of the span rarely has a small denominator, so the difference has to be rounded.
#[test]
fn durations_resolve_from_any_start() {
    let bpm = 137.21;
    let snapshot = project_at(bpm);
    let clock = project_clock(&snapshot).unwrap();
    for start in [
        common::beat(1, 3),
        common::beat(4_001, 96),
        common::beat(7, 1),
    ] {
        for seconds in [0.0, 0.1, 1.234_567, 61.7] {
            let beats = seconds * bpm / 60.0;
            close(clock.beats_for(start, seconds).unwrap(), beats);
            close(
                resolve_beat_duration(&snapshot, start, seconds).unwrap(),
                beats,
            );
        }
    }
}

#[test]
fn source_offsets_span_the_beats_before_a_clip() {
    let clock = project_clock(&project_at(137.21)).unwrap();
    let offset = clock.source_offset(common::beat(4_001, 96), 1.5).unwrap();
    close(offset, 1.5 * 137.21 / 60.0);
    // A skip longer than the time before the clip counts from the start of the Project.
    let offset = clock.source_offset(common::beat(1, 3), 1.5).unwrap();
    close(offset, 1.5 * 137.21 / 60.0);
}

#[test]
fn unusable_durations_are_rejected() {
    let clock = project_clock(&project_at(120.0)).unwrap();
    for seconds in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(clock.beats_for(Beat::ZERO, seconds).is_err());
        assert!(clock.source_offset(Beat::ZERO, seconds).is_err());
    }
}
