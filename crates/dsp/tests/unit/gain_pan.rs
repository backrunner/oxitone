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
