use super::common::*;

#[test]
fn density_processors_boost_quiet_detail_control_hot_signals_and_preserve_silence() {
    for id in ["oxitone.compactor", "oxitone.multiband-dynamics"] {
        let input = sine(1000., 0.003, 48000);
        let mut instance = configured(id, &[("upwardDb", 24.)]);
        let out = render(instance.as_mut(), &input, &input, 128);
        assert!(rms(&out[0][24000..]) > rms(&input[24000..]) * 1.5, "{id}");
        instance.reset();
        assert_eq!(
            render(instance.as_mut(), &vec![0.; 4096], &vec![0.; 4096], 128),
            [vec![0.; 4096], vec![0.; 4096]]
        );
    }
    let input = sine(1000., 0.7, 48000);
    let mut instance = configured(
        "oxitone.multiband-dynamics",
        &[("depth", 1.), ("upwardDb", 0.)],
    );
    let out = render(instance.as_mut(), &input, &input, 128);
    assert!(rms(&out[0][24000..]) < rms(&input[24000..]) * 0.4);
}

#[test]
fn lr4_crossover_sum_has_flat_magnitude_at_zero_depth() {
    for hz in [40., 180., 1000., 2800., 8000.] {
        let input = sine(hz, 0.2, 24000);
        let mut instance = configured("oxitone.multiband-dynamics", &[("depth", 0.)]);
        let out = render(instance.as_mut(), &input, &input, 127);
        let ratio = rms(&out[0][12000..]) / rms(&input[12000..]);
        assert!((ratio - 1.).abs() < 0.005, "{hz}: {ratio}");
    }
}

#[test]
fn mastering_limiter_holds_lookahead_peaks_and_bounds_reconstructed_output() {
    for release in [5., 1000.] {
        let mut input = sine(11000., 2., 24000);
        input[12001] = 8.;
        input[12177] = -6.;
        let right: Vec<_> = input.iter().map(|v| *v * 0.3).collect();
        let mut instance = configured(
            "oxitone.limiter",
            &[("ceilingDb", -1.), ("releaseMs", release)],
        );
        let out = render(instance.as_mut(), &input, &right, 127);
        let mut meter = oxitone_mixer::TruePeakMeter::new(256);
        for (left, right) in out[0].chunks(256).zip(out[1].chunks(256)) {
            meter.add_block(left, right);
        }
        assert!(
            meter.true_peak() <= 10f32.powf(-1. / 20.) + 1e-4,
            "{release}: true peak {}",
            meter.true_peak()
        );
        assert!(out[0]
            .iter()
            .zip(&out[1])
            .all(|(a, b)| (*a * 0.3 - *b).abs() < 2e-6));
        assert!(rms(&out[0][4000..8000]) > 0.1);
    }

    // Zero-dB protection ceiling must hold ITU-R BS.1770 4x true peak strictly <= 0.0 dBTP
    // even under dense broadband drum + sub transients with 2-stage half-band Gibbs ripple.
    let mut broadband = vec![0.0f32; 24000];
    let mut rng = 0x9E37_79B9u32;
    for (i, s) in broadband.iter_mut().enumerate() {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let sub = (i as f64 * 55.0 * core::f64::consts::TAU / RATE).sin() as f32;
        let env = if i % 2400 < 400 { 2.4 } else { 0.8 };
        *s = (sub * 1.4 + noise * 1.6) * env;
    }
    let mut zero_ceil = configured("oxitone.limiter", &[("ceilingDb", 0.), ("releaseMs", 30.)]);
    let out = render(zero_ceil.as_mut(), &broadband, &broadband, 128);
    let mut meter = oxitone_mixer::TruePeakMeter::new(256);
    for (left, right) in out[0].chunks(256).zip(out[1].chunks(256)) {
        meter.add_block(left, right);
    }
    assert!(
        meter.flushed_true_peak() <= 1.0,
        "0 dB ceiling exceeded 0 dBTP: {}",
        meter.flushed_true_peak()
    );
}

#[test]
fn limiting_a_loud_bass_leaves_a_quiet_high_tone_clean() {
    // Two bass notes beat against each other, so 4 dB of limiting moves the gain all the time.
    // Whatever that adds around the 3 kHz probe is heard as grit on every quiet detail of a mix.
    // A gain that steps instead of ramping measures 8 to 10 dB worse than these floors allow.
    let second = RATE as usize;
    let tone = |hz: f64, amp: f64| sine(hz, amp, 2 * second);
    let (low, high, probe) = (tone(60., 0.8), tone(100., 0.6), tone(3010., 0.01));
    let input: Vec<f32> = (0..2 * second)
        .map(|n| low[n] + high[n] + probe[n])
        .collect();
    for (id, params, floor_db) in [
        ("oxitone.limiter", &[][..], -32.),
        (
            "oxitone.maximizer",
            &[("thresholdDb", 0.), ("character", 0.)][..],
            -38.,
        ),
    ] {
        let mut instance = configured(id, params);
        let out = render(instance.as_mut(), &input, &input, 128);
        let settled = &out[0][second..];
        let probe = amplitude(settled, 3010.);
        // Every product of the three tones lies on a multiple of 10 Hz.
        let junk: f64 = (-40..=40)
            .filter(|step| *step != 0)
            .map(|step| amplitude(settled, 3010. + 10. * step as f64).powi(2))
            .sum();
        let relative_db = 10. * (junk / probe.powi(2)).log10();
        assert!(
            relative_db < floor_db,
            "{id}: {relative_db} dB against the probe"
        );
    }
}

#[test]
fn gate_range_and_hysteresis_hold_a_quiet_signal_without_chatter() {
    let mut instance = configured(
        "oxitone.gate",
        &[
            ("thresholdDb", -20.),
            ("hysteresisDb", 12.),
            ("holdMs", 0.),
            ("releaseMs", 1.),
            ("rangeDb", -12.),
        ],
    );
    let loud = vec![0.2; 2048];
    let quiet = vec![0.05; 4096];
    let closed = vec![0.001; 8192];
    render(instance.as_mut(), &loud, &loud, 128);
    let held = render(instance.as_mut(), &quiet, &quiet, 128);
    assert!(held[0][4000] > 0.049);
    let shut = render(instance.as_mut(), &closed, &closed, 128);
    assert!((shut[0][8000] - 0.001 * 10f32.powf(-12. / 20.)).abs() < 1e-7);
}
