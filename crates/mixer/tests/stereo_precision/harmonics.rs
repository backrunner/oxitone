use super::run;

#[test]
fn warmth_retains_the_last_fraction_of_aligned_dry_signal() {
    let mut input = [[0.; 2]; 129];
    input[0] = [65_536., -65_536.];
    let mix = 1. - 2.0f64.powi(-25);
    let wet = run("oxitone.warmth", &[("amount", 1.)], &input);
    let got = run("oxitone.warmth", &[("amount", mix)], &input);
    for ch in 0..2 {
        let want = f64::from(input[0][ch]) * (1. - mix) + f64::from(wet[72][ch]) * mix;
        assert_eq!(got[72][ch], want as f32);
    }
}

fn check_biased_response(id: &str, settings: &[(&str, f64)]) {
    let impulse = |level: f32| {
        let mut input = [[0.; 2]; 512];
        input[0] = [level; 2];
        run(id, settings, &input)
            .into_iter()
            .map(move |v| f64::from(v[0]) / f64::from(level))
    };
    let reference = impulse(2.0f32.powi(-17)).collect::<Vec<_>>();
    assert!(reference.iter().any(|v| v.abs() > 0.1));
    for level in [2.0f32.powi(-23), 2.0f32.powi(-50)] {
        let peak_error = impulse(level)
            .zip(&reference)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(peak_error < 0.0001, "{id} level={level} error={peak_error}");
    }
}

#[test]
fn biased_exciter_preserves_the_small_signal_response() {
    check_biased_response(
        "oxitone.exciter",
        &[("midAmount", 0.), ("highAmount", 1.), ("color", -1.)],
    );
}

#[test]
fn asymmetric_distortion_preserves_the_small_signal_response() {
    check_biased_response("oxitone.distortion", &[("mode", 3.), ("bias", 0.5)]);
}

#[test]
fn biased_warmth_preserves_the_small_signal_response() {
    for mode in [0., 1.] {
        check_biased_response("oxitone.warmth", &[("character", mode), ("amount", 1.)]);
    }
}

#[test]
fn biased_tape_preserves_the_small_signal_response() {
    check_biased_response(
        "oxitone.tape",
        &[("bias", -0.75), ("wow", 0.), ("flutter", 0.)],
    );
}
