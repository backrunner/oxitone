use super::{SaturationParams, SaturationStage};

fn measure_harmonic(samples: &[f64], freq_hz: f64, rate: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, &s) in samples.iter().enumerate() {
        let phase = std::f64::consts::TAU * freq_hz * n as f64 / rate;
        re += s * phase.cos();
        im -= s * phase.sin();
    }
    2.0 * (re * re + im * im).sqrt() / samples.len() as f64
}

#[test]
fn silence_produces_exact_zero_across_all_circuits_and_biases() {
    for mode in 0..=3 {
        let mut stage = SaturationStage::default();
        stage.prepare(48_000.0);
        let p = SaturationParams::from_controls(mode, 18.0, 0.85, 0.6, 1.0);
        for _ in 0..256 {
            let y = stage.process([0.0, 0.0], &p);
            assert_eq!(y, [0.0, 0.0], "non-zero quiescent output in mode {mode}");
        }
    }
}

#[test]
fn tube_generates_even_and_odd_harmonics_and_circuits_differ() {
    let rate = 48_000.0;
    let mut signatures = Vec::new();
    for mode in 0..=3 {
        let mut stage = SaturationStage::default();
        stage.prepare(rate);
        let p = SaturationParams::from_controls(mode, 14.0, 0.35, 0.1, 1.0);
        let mut settled = Vec::with_capacity(4800);
        for n in 0..6000 {
            let x = 0.65 * (std::f64::consts::TAU * 200.0 * n as f64 / rate).sin();
            let y = stage.process([x, x], &p);
            if n >= 1200 {
                settled.push(y[0]);
            }
        }
        let h1 = measure_harmonic(&settled, 200.0, rate);
        let h2 = measure_harmonic(&settled, 400.0, rate);
        let h3 = measure_harmonic(&settled, 600.0, rate);
        assert!(h1 > 0.25 && h1 < 1.1, "mode {mode} h1={h1}");
        assert!(
            h2 + h3 > 0.02,
            "mode {mode} generated insufficient harmonics"
        );
        if mode == 0 {
            assert!(
                h2 > 0.015,
                "tube mode should add audible 2nd harmonic: h2={h2}"
            );
        }
        signatures.push((h1, h2, h3));
    }
    for i in 0..signatures.len() {
        for j in (i + 1)..signatures.len() {
            let d = (signatures[i].0 - signatures[j].0).abs()
                + (signatures[i].1 - signatures[j].1).abs()
                + (signatures[i].2 - signatures[j].2).abs();
            assert!(d > 1e-3, "modes {i} and {j} were indistinguishable");
        }
    }
}

#[test]
fn parallel_mix_avoids_low_frequency_phase_cancellation_while_blocking_asymmetric_dc() {
    let rate = 48_000.0;
    let mut stage = SaturationStage::default();
    stage.prepare(rate);
    let p_sub = SaturationParams::from_controls(2, 0.0, 0.0, 0.0, 0.5);
    let p_dry = SaturationParams::from_controls(2, 0.0, 0.0, 0.0, 0.05);
    let p_wet = SaturationParams::from_controls(2, 0.0, 0.0, 0.0, 1.0);
    let measure_mode = |p: &SaturationParams| -> f64 {
        let mut st = SaturationStage::default();
        st.prepare(rate);
        let mut settled = Vec::with_capacity(4800);
        for n in 0..7200 {
            let x = 0.05 * (std::f64::consts::TAU * 24.0 * n as f64 / rate).sin();
            let y = st.process([x, x], p)[0];
            if n >= 2400 {
                settled.push(y);
            }
        }
        measure_harmonic(&settled, 24.0, rate)
    };
    let h1_mix = measure_mode(&p_sub);
    let h1_lo = measure_mode(&p_dry);
    let h1_hi = measure_mode(&p_wet);
    // Linear interpolation between mix=0.05 and mix=1.0 (`t = (0.5 - 0.05) / 0.95`) equals `h1_mix`
    // only when dry and wet share identical LF phase (no wet-only IIR DC-blocker phase shift).
    let t = (0.5 - 0.05) / 0.95;
    let expected = h1_lo + t * (h1_hi - h1_lo);
    let diff_db = 20.0 * (h1_mix / expected).log10();
    assert!(
        diff_db.abs() < 0.02,
        "dry/wet LF phase mismatch caused sub-bass cancellation: {diff_db} dB"
    );

    // Heavily biased tube saturation at default 0.65 mix still blocks DC offset after blending.
    stage.reset();
    let p_biased = SaturationParams::from_controls(0, 20.0, 0.9, 0.0, 0.65);
    let mut dc_sum = 0.0;
    let window = 24_000;
    for n in 0..(24_000 + window) {
        let x = 0.7 * (std::f64::consts::TAU * 180.0 * n as f64 / rate).sin();
        let y = stage.process([x, x], &p_biased)[0];
        if n >= 24_000 {
            dc_sum += y;
        }
    }
    let dc_mean = (dc_sum / window as f64).abs();
    assert!(dc_mean < 2e-3, "post-blend DC blocker leaked DC: {dc_mean}");
}

#[test]
fn live_drive_mode_switching_crossfades_without_step_clicks() {
    let rate = 48_000.0;
    let mut stage = SaturationStage::default();
    stage.prepare(rate);
    let modes = [0u8, 2, 3, 1, 0];
    let mut prev = 0.0;
    let mut max_step = 0.0_f64;
    for n in 0..5000 {
        let mode = modes[(n / 1000) % modes.len()];
        let p = SaturationParams::from_controls(mode, 18.0, 0.6, 0.35, 1.0);
        let x = 0.8 * (std::f64::consts::TAU * 220.0 * n as f64 / rate).sin();
        let y = stage.process([x, x], &p)[0];
        if n > 100 {
            max_step = max_step.max((y - prev).abs());
        }
        prev = y;
    }
    assert!(
        max_step < 0.12,
        "live driveMode transition produced a click discontinuity: max_step={max_step}"
    );
}
