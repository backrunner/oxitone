use super::{DigitalParams, DigitalStage};

#[test]
fn zero_mix_is_exact_passthrough_and_crush_creates_discrete_levels() {
    let mut stage = DigitalStage::default();
    let dry_p = DigitalParams {
        mode: 1,
        bits: 4.0,
        rate_hz: 4000.0,
        jitter: 0.5,
        mix: 0.0,
    };
    for n in 0..128 {
        let x = (n as f64 * 0.13).sin();
        assert_eq!(stage.process([x, -x], 48_000.0, &dry_p), [x, -x]);
    }

    stage.reset();
    let crush_p = DigitalParams {
        mode: 1,
        bits: 3.0,
        rate_hz: 8000.0,
        jitter: 0.0,
        mix: 1.0,
    };
    let mut levels = std::collections::BTreeSet::new();
    let mut held_runs = 0usize;
    let mut prev = f64::NAN;
    for n in 0..480 {
        let x = (std::f64::consts::TAU * 330.0 * n as f64 / 48_000.0).sin();
        let y = stage.process([x, x], 48_000.0, &crush_p)[0];
        if (y - prev).abs() < 1e-12 {
            held_runs += 1;
        }
        prev = y;
        levels.insert((y * 1000.0).round() as i32);
    }
    assert!(held_runs > 300, "8 kHz S&H at 48 kHz must hold samples");
    assert!(
        levels.len() <= 9,
        "3-bit uniform crush exceeded discrete step budget: {}",
        levels.len()
    );
}

#[test]
fn wavefold_and_jitter_are_deterministic_across_resets() {
    let mut stage = DigitalStage::default();
    let p = DigitalParams {
        mode: 2,
        bits: 8.0,
        rate_hz: 9600.0,
        jitter: 0.75,
        mix: 1.0,
    };
    let run = |s: &mut DigitalStage| -> Vec<f64> {
        (0..256)
            .map(|n| {
                let x = 0.95 * (n as f64 * 0.09).sin();
                s.process([x, x], 48_000.0, &p)[0]
            })
            .collect()
    };
    let first = run(&mut stage);
    stage.reset();
    let second = run(&mut stage);
    assert_eq!(first, second);
}

#[test]
fn adaa1_wavefolder_suppresses_inharmonic_aliasing_at_base_rate() {
    let rate = 48_000.0;
    let f0 = 4_137.0;
    let n_settled = 8_192;
    let warmup = 256;

    let mut stage = DigitalStage::default();
    let p = DigitalParams {
        mode: 2,
        bits: 24.0,
        rate_hz: rate,
        jitter: 0.0,
        mix: 1.0,
    };

    let mut adaa_sig = Vec::with_capacity(n_settled);
    let mut naive_sig = Vec::with_capacity(n_settled);
    for n in 0..(warmup + n_settled) {
        let x = 0.95 * (std::f64::consts::TAU * f0 * n as f64 / rate).sin();
        let y_adaa = stage.process([x, x], rate, &p)[0];
        let y_naive = super::wavefold(x * 1.45);
        if n >= warmup {
            adaa_sig.push(y_adaa);
            naive_sig.push(y_naive);
        }
    }

    // Measure folded odd-harmonic alias bins below fundamental (e.g. |48000 - 11*4137| = 2493 Hz,
    // |48000 - 13*4137| = 5781 Hz, |2*48000 - 23*4137| = 849 Hz).
    let alias_freqs = [849.0, 2_493.0, 5_781.0];
    let measure_power = |sig: &[f64], freqs: &[f64]| -> f64 {
        let mut total = 0.0;
        for &freq in freqs {
            let (mut re, mut im) = (0.0, 0.0);
            for (k, &s) in sig.iter().enumerate() {
                // Hann window isolates narrowband alias spurs cleanly.
                let w = 0.5 * (1.0 - (std::f64::consts::TAU * k as f64 / sig.len() as f64).cos());
                let ph = std::f64::consts::TAU * freq * k as f64 / rate;
                re += s * w * ph.cos();
                im -= s * w * ph.sin();
            }
            total += re * re + im * im;
        }
        total
    };

    let p_naive = measure_power(&naive_sig, &alias_freqs);
    let p_adaa = measure_power(&adaa_sig, &alias_freqs);
    let reduction_db = 10.0 * (p_naive / p_adaa.max(1e-30)).log10();
    assert!(
        reduction_db > 12.0,
        "ADAA1 wavefolder failed to suppress alias spurs sufficiently: {reduction_db:.2} dB"
    );
}
