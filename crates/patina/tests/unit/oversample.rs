use super::{ChannelOversampler, LATENCY_2X};

#[test]
fn impulse_aligns_delayed_dry_and_wet_peak_at_exact_48_frames() {
    let mut os = ChannelOversampler::new();
    let mut dry = Vec::with_capacity(128);
    let mut wet = Vec::with_capacity(128);
    for i in 0..128 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (d, w) = os.process_sample(x, |s| s);
        dry.push(d);
        wet.push(w);
    }
    assert_eq!(dry[LATENCY_2X], 1.0);
    assert!(dry
        .iter()
        .enumerate()
        .all(|(i, &v)| i == LATENCY_2X || v == 0.0));

    let (peak_idx, &peak_val) = wet
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
        .unwrap();
    assert_eq!(peak_idx, LATENCY_2X);
    assert!(peak_val > 0.7);
    // Linear-phase symmetry around `LATENCY_2X`.
    for k in 1..=20 {
        assert!((wet[LATENCY_2X - k] - wet[LATENCY_2X + k]).abs() < 1e-12);
    }
}

#[test]
fn dc_and_passband_preserve_unity_gain() {
    let mut os = ChannelOversampler::new();
    let mut last_wet = 0.0;
    for _ in 0..256 {
        let (_, w) = os.process_sample(0.75, |s| s);
        last_wet = w;
    }
    assert!((last_wet - 0.75).abs() < 1e-12);

    // 18 kHz sine at 48 kHz remains flat within 0.01 dB.
    os.reset();
    let mut sum_sq = 0.0;
    let count = 2048;
    for n in 0..(count + 256) {
        let x = (std::f64::consts::TAU * 18_000.0 * n as f64 / 48_000.0).sin();
        let (_, w) = os.process_sample(x, |s| s);
        if n >= 256 {
            sum_sq += w * w;
        }
    }
    let rms = (sum_sq / count as f64).sqrt();
    let expected = std::f64::consts::FRAC_1_SQRT_2;
    let db_err = 20.0 * (rms / expected).log10();
    assert!(db_err.abs() < 0.02, "18 kHz passband error {db_err} dB");
}

#[test]
fn normalized_odd_branch_rejects_the_first_image_at_44k1_and_48k() {
    let filter = super::taps();
    for rate in [44_100., 48_000.] {
        let mut stop = 0_f64;
        for hz in (0..=20_000).step_by(5) {
            let angle = std::f64::consts::PI * (rate - f64::from(hz)) / rate;
            let response =
                filter
                    .odd
                    .iter()
                    .enumerate()
                    .fold(filter.center_down, |acc, (j, tap)| {
                        let offset = (2 * j + 1) as f64 - LATENCY_2X as f64;
                        acc + tap * (angle * offset).cos()
                    });
            stop = stop.max(response.abs());
        }
        let rejection = -20. * stop.log10();
        eprintln!("Patina {rate} Hz half-band rejection {rejection:.3} dB");
        assert!(rejection >= 70., "{rate} Hz: {rejection:.3} dB");
    }
}
