use super::*;

#[test]
fn pointer_follows_each_tick_and_preserves_unity() {
    assert_eq!(gain(0.), 0.);
    assert_eq!(gain(0.8), 1.);
    assert!((gain(1.) - 2.).abs() < 1e-12);
    assert!(position(1.) - position(0.25) > 0.34);
    for i in 1..=1000 {
        let x = f64::from(i) / 1000.;
        assert!((position(gain(x)) - x).abs() < 1e-12);
        assert!(gain(x) > gain(x - 0.001));
    }
}

#[test]
fn both_send_rails_cover_the_full_supported_range() {
    assert_eq!(send_position(0.), 0.);
    assert_eq!(send_position(1.), 1.);
    assert_eq!(send_gain(-0.2), 0.);
    assert_eq!(send_gain(1.2), 1.);
    for i in 0..=1000 {
        let x = f64::from(i) / 1000.;
        assert!((send_position(send_gain(x)) - x).abs() < 1e-12);
        assert!((send_gain(send_position(x)) - x).abs() < 1e-12);
    }
}
