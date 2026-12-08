use super::*;

#[test]
fn single_voice_is_unity_center() {
    let p = plan_unison(1, 50.0, 1.0);
    assert_eq!(p.count, 1);
    assert_eq!(p.ratios[0], 1.0);
    assert_eq!(p.pans[0], 0.0);
    assert_eq!(p.gains[0], 1.0);
}

#[test]
fn detune_is_symmetric_and_constant_power() {
    let p = plan_unison(5, 24.0, 0.8);
    assert_eq!(p.count, 5);
    for i in 0..5 {
        let j = 4 - i;
        assert!((p.ratios[i] * p.ratios[j] - 1.0).abs() < 1e-12);
        assert!((p.pans[i] + p.pans[j]).abs() < 1e-6);
    }
    assert_eq!(p.ratios[2], 1.0);
    let power: f32 = p.gains[..5].iter().map(|g| g * g).sum();
    assert!((power - 1.0).abs() < 1e-6);
    assert!((p.ratios[4] - 2f64.powf(24.0 / 1200.0)).abs() < 1e-12);
}

#[test]
fn voice_count_is_capped() {
    assert_eq!(plan_unison(64, 10.0, 1.0).count, MAX_UNISON);
    assert_eq!(plan_unison(0, 10.0, 1.0).count, 1);
}
