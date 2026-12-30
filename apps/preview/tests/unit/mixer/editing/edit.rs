use super::{adjust, pan_delta, Control};

#[test]
fn pan_locks_the_first_intended_axis_and_preserves_subtle_releases() {
    let mut axis = None;
    assert_eq!(pan_delta(&mut axis, 0., 1., false), None);
    assert_eq!(pan_delta(&mut axis, 8., 1., false), Some(8.));
    assert_eq!(pan_delta(&mut axis, 0.5, -8., false), Some(0.5));
    assert_eq!(pan_delta(&mut axis, 0., -4., true), Some(0.));
    let mut next = None;
    assert_eq!(pan_delta(&mut next, 0.5, -5., false), Some(-5.));
    assert_eq!(pan_delta(&mut next, 6., 1., true), Some(1.));
    assert_eq!(pan_delta(&mut None, -1., 0., true), Some(-1.));
}

#[test]
fn fader_has_silence_unity_and_six_db_ceiling() {
    for height in [80., 108., 160., 388., 728.] {
        let travel = f64::from(crate::mixer::strip::scale::travel(height));
        assert_eq!(adjust(&Control::Level, 1., -travel, travel), 0.);
        assert!((adjust(&Control::Level, 0., 0.8 * travel, travel) - 1.).abs() < 1e-9);
        assert!((adjust(&Control::Level, 1., travel, travel) - 2.).abs() < 1e-9);
        assert_eq!(adjust(&Control::Pan, 0., 250., travel), 1.);
    }
}
