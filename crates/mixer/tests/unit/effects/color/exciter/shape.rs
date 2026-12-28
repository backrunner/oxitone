use super::shape;

#[test]
fn biased_curve_matches_the_original_pade_law_including_saturation() {
    let pade = |x: f64| {
        let x = x.clamp(-3., 3.);
        x * (27. + x * x) / (27. + 9. * x * x)
    };
    for i in -8192..=8192 {
        let x = f64::from(i) / 1024.;
        for odd in [0., 0.125, 0.5, 1.] {
            let want = (pade(x + 0.5) - pade(0.5)) * (1. - odd) + pade(x) * odd;
            assert_eq!(shape(x, odd), want as f32);
        }
    }
}

#[test]
fn zero_bias_and_small_signal_slope_survive_below_the_offset_ulp() {
    assert_eq!(shape(0., 0.), 0.);
    // P'(1/2) = 1225/1521.
    for x in [2.0f64.powi(-64), -2.0f64.powi(-96)] {
        assert_eq!(shape(x, 0.), (x * 1225. / 1521.) as f32);
        assert_eq!(shape(x, 1.), x as f32);
    }
}
