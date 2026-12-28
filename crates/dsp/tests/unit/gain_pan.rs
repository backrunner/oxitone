use super::*;

#[test]
fn equal_power_center_is_minus_3db() {
    let (l, r) = equal_power_gains(0.0);
    assert!((l - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    assert!((r - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    for i in -10..=10 {
        let (l, r) = equal_power_gains(i as f32 / 10.0);
        assert!((l * l + r * r - 1.0).abs() < 1e-5);
    }
}

#[test]
fn ramp_reaches_target_on_last_sample() {
    let mut buf = vec![1.0f32; 8];
    apply_gain_ramp(&mut buf, 0.0, 1.0);
    assert_eq!(buf[7], 1.0);
    assert_eq!(buf[0], 0.125);
}

#[test]
fn one_pole_converges_and_snaps() {
    let mut s = OnePoleSmoother::new(48_000.0, 1.0);
    s.snap(0.0);
    s.set_target(1.0);
    for _ in 0..100_000 {
        s.next_sample();
    }
    assert_eq!(s.value(), 1.0);
}

#[test]
fn linear_smoother_hits_target_exactly() {
    let mut s = LinearSmoother::new(0.0);
    s.set_target(0.7, 64);
    for _ in 0..64 {
        s.next_sample();
    }
    assert!((s.value() - 0.7).abs() < 1e-6);
    assert_eq!(s.next_sample(), s.value());
}

#[test]
fn slow_gain_at_high_rate_settles_and_preserves_the_ramp_shape() {
    let mut pole = OnePoleSmoother::new(192_000., 100.);
    pole.set_target(1.);
    for _ in 0..384_000 {
        pole.next_sample();
    }
    assert!(pole.is_settled(), "stalled at {}", pole.value());
    let mut ramp = LinearSmoother::new(1.);
    ramp.set_target(1.001, 192_000);
    for _ in 0..96_000 {
        ramp.next_sample();
    }
    assert!(
        (ramp.value() - 1.0005).abs() < 2e-7,
        "stalled at {}",
        ramp.value()
    );
}

#[test]
fn width_preserves_unity_near_unity_and_narrow_anti_phase_signals() {
    let small = 2.0f64.powi(-80);
    assert_eq!(stereo_width(1., small, 1.), [1., small]);
    assert_eq!(stereo_width(1., -1., small), [small, -small]);
    assert_eq!(stereo_width(0.75, -0.25, 0.), [0.25, 0.25]);
    assert_eq!(stereo_width(0.75, -0.25, 2.), [1.25, -0.75]);
    let delta = 2.0f64.powi(-40);
    assert_eq!(
        stereo_width(0., 1., 1. + delta),
        [-delta * 0.5, 1. + delta * 0.5]
    );
}

#[test]
fn dry_wet_keeps_identical_signal_and_does_not_subtract_the_wet_endpoint() {
    let quiet = 2.0f32.powi(-80);
    assert_eq!(mix_dry_wet(1., quiet, 1.), quiet);
    for mix in [0., 0.000_001, 0.1, 0.37, 0.75, 1.] {
        for value in [-1., -0.7, quiet, 0.3, f32::MAX] {
            assert_eq!(mix_dry_wet(value, value, mix), value);
        }
    }
    let delta = 2.0f64.powi(-30);
    assert_eq!(mix_dry_wet(1., -1., 0.5 + delta), (-2. * delta) as f32);
}
