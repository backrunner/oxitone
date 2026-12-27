use super::{cycles, sample};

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
