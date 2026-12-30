use super::{cycles, sample, Sweep};
use std::time::{Duration, Instant};

#[test]
fn bounded_interpolation_wraps_and_finishes_without_further_audio() {
    let base = Instant::now();
    let at = |ms| base + Duration::from_millis(ms);
    let pose = |frame, turns, ms| Sweep {
        epoch: 0,
        frame,
        clock: (Some(4.), None),
        at: at(ms),
        from: turns,
        to: turns,
        seconds: 0.,
    };
    let last = pose(12000, 0.96, 0);
    let next = pose(13920, 1.12, 40).between(Some(last), 48000);
    assert!((next.position(at(60)).0 - 1.04).abs() < 1e-6);
    assert_eq!(next.position(at(1000)), (1.12, false));
    assert_eq!(pose(13920, 1.12, 70).between(Some(next), 48000), next);
    let wrap = pose(0, 0., 80);
    assert_eq!(wrap.between(Some(next), 48000), wrap);
    let seek = Sweep {
        epoch: 1,
        ..pose(14400, 1.2, 80)
    };
    assert_eq!(seek.between(Some(next), 48000), seek);
    let rate = Sweep {
        clock: (Some(8.), None),
        ..pose(14400, 2.4, 80)
    };
    assert_eq!(rate.between(Some(next), 48000), rate);
    let gap = pose(16800, 1.4, 750);
    assert_eq!(gap.between(Some(next), 48000), gap);
}

#[test]
fn phase_follows_hertz_seconds_or_beats() {
    assert_eq!(cycles(Some(0.5), None, 3., 6.), 1.5);
    assert_eq!(cycles(None, Some((2., true)), 3., 6.), 1.5);
    assert_eq!(cycles(None, Some((4., false)), 3., 6.), 1.5);
    assert_eq!(cycles(None, Some((0., false)), 3., 6.), 0.);
}

#[test]
fn markers_stay_on_the_drawn_curve() {
    let points = [(0., 0.2), (0.5, 0.6), (1., 0.4)];
    assert!((sample(&points, 0.25).unwrap() - 0.4).abs() < 1e-6);
    assert!((sample(&points, 0.75).unwrap() - 0.5).abs() < 1e-6);
    assert!(sample(&points, 0.).is_some());
    assert!(sample(&[], 0.5).is_none());
}
