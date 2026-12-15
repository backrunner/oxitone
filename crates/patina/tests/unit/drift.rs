use super::{DriftParams, DriftStage};

#[test]
fn zero_drift_delays_impulse_by_exact_nominal_latency() {
    let mut stage = DriftStage::default();
    stage.prepare(48_000.0);
    let lat = stage.latency_frames();
    assert_eq!(lat, 240);
    let p = DriftParams {
        wow: 0.0,
        flutter: 0.0,
        drift_rate: 1.0,
        dropout: 0.0,
        stereo_spread: 1.0,
    };
    for i in 0..400 {
        let x = if i == 0 { [0.875, -0.5] } else { [0.0, 0.0] };
        let y = stage.process(x, &p);
        if i == lat {
            assert!((y[0] - 0.875).abs() < 1e-6);
            assert!((y[1] + 0.5).abs() < 1e-6);
        } else {
            assert_eq!(y, [0.0, 0.0]);
        }
    }
}

#[test]
fn wow_and_dropouts_modulate_phase_and_level_deterministically() {
    let mut stage = DriftStage::default();
    stage.prepare(48_000.0);
    let p = DriftParams {
        wow: 0.65,
        flutter: 0.35,
        drift_rate: 1.2,
        dropout: 0.9,
        stereo_spread: 0.8,
    };
    let mut min_env = 1.0f64;
    let mut stereo_diff = 0.0f64;
    for n in 0..24_000 {
        let s = (std::f64::consts::TAU * 1000.0 * n as f64 / 48_000.0).sin();
        let y = stage.process([s, s], &p);
        if n > 1000 {
            stereo_diff = stereo_diff.max((y[0] - y[1]).abs());
        }
        if n > 8_000 && n % 480 == 0 {
            // Check 10 ms window peak to observe dropout dip.
            let mut peak = 0.0f64;
            for k in 0..240 {
                let sk = (std::f64::consts::TAU * 1000.0 * (n + k) as f64 / 48_000.0).sin();
                let yk = stage.process([sk, sk], &p);
                peak = peak.max(yk[0].abs());
            }
            min_env = min_env.min(peak);
        }
    }
    assert!(
        stereo_diff > 0.02,
        "stereo drift spread did not decorrelate L/R"
    );
    assert!(
        min_env < 0.75,
        "dropout failed to attenuate signal envelope: min_env={min_env}"
    );
}

#[test]
fn f64_ring_preserves_sub_f32_precision_and_lagrange_is_passive() {
    let mut stage = DriftStage::default();
    stage.prepare(48_000.0);
    let lat = stage.latency_frames();
    let clean = DriftParams {
        wow: 0.0,
        flutter: 0.0,
        drift_rate: 1.0,
        dropout: 0.0,
        stereo_spread: 0.0,
    };
    // Input includes a 1e-11 perturbation below f32 mantissa resolution (~6e-8).
    let exact = 0.5_f64 + 1.25e-11;
    let mut observed = 0.0;
    for i in 0..=lat {
        let x = if i == 0 { [exact, -exact] } else { [0.0, 0.0] };
        observed = stage.process(x, &clean)[0];
    }
    assert!(
        (observed - exact).abs() < 1e-15,
        "f64 ring truncated signal precision: got {observed}, expected {exact}"
    );

    // Passive 3rd-order Lagrange never overshoots unity gain across any fractional delay.
    for step in 0..=16 {
        let d = 10.0 + f64::from(step) / 16.0;
        stage.reset();
        let mut max_amp = 0.0_f64;
        for n in 0..2400 {
            let s = (std::f64::consts::TAU * 14_000.0 * n as f64 / 48_000.0).sin();
            stage.ring[stage.write_pos] = [s, s];
            let y = stage.read_channel(0, d);
            if n > 64 {
                max_amp = max_amp.max(y.abs());
            }
            stage.write_pos = (stage.write_pos + 1) & stage.mask;
        }
        assert!(
            max_amp <= 1.000_001,
            "Lagrange fractional delay d={d} exceeded passive unity bound: {max_amp}"
        );
    }
}
