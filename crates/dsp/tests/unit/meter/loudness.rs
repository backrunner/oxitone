use super::*;

#[test]
fn k_weighting_matches_both_bs1770_tables_at_48k() {
    let reference = [
        BiquadCoeffs {
            b0: 1.53512485958697,
            b1: -2.69169618940638,
            b2: 1.19839281085285,
            a1: -1.69065929318241,
            a2: 0.73248077421585,
        },
        BiquadCoeffs {
            b0: 1.,
            b1: -2.,
            b2: 1.,
            a1: -1.99004745483398,
            a2: 0.99007225036621,
        },
    ];
    for (mut actual, coefficients) in k_weighting(48000).into_iter().zip(reference) {
        let mut expected = BiquadF64::new(coefficients);
        for n in 0..4096 {
            let x = if n == 0 { 1. } else { 0. };
            assert!((actual.next(x) - expected.next(x)).abs() < 1e-8);
        }
    }
}

#[test]
fn integrated_gate_keeps_the_absolute_floor_after_relative_gating() {
    let hop = |level: f64| LoudnessHop {
        energy: 10f64.powf((level + 0.691) / 10.),
        frames: 1,
    };
    let mut hops = vec![hop(-69.); 20];
    hops.extend([hop(-74.); 20]);
    let level = integrated_lufs(&hops);
    assert!((-69.1..=-69.).contains(&level), "{level}");
    assert_eq!(
        integrated_lufs(&[hop(f64::NEG_INFINITY); 4]),
        f64::NEG_INFINITY
    );
    assert_eq!(integrated_lufs(&[hop(0.); 3]), f64::NEG_INFINITY);
}

#[test]
fn k_weighting_1khz_gain_is_invariant_across_sample_rates() {
    let measure_1khz_db = |sr: u32| -> f64 {
        let mut stages = k_weighting(sr);
        let frames = sr as usize;
        let mut energy = 0.0f64;
        let settle = frames / 2;
        for n in 0..frames {
            let x = (std::f64::consts::TAU * 1000.0 * n as f64 / sr as f64).sin() as f32;
            let s0 = stages[0].next_f64(f64::from(x));
            let y = stages[1].next_f64(s0);
            if n >= settle {
                energy += y * y;
            }
        }
        let rms_out = (energy / (frames - settle) as f64).sqrt();
        20.0 * (rms_out * std::f64::consts::SQRT_2).log10()
    };
    let ref_48k = measure_1khz_db(48_000);
    for sr in [16_000, 44_100, 96_000, 192_000] {
        let db = measure_1khz_db(sr);
        let tol = if sr < 44_100 { 0.06 } else { 0.01 };
        assert!(
            (db - ref_48k).abs() < tol,
            "1 kHz K-weighting at {sr} Hz = {db:.4} dB vs 48 kHz {ref_48k:.4} dB"
        );
    }
}

#[test]
fn absolute_tenth_boundaries_stay_aligned_for_an_hour() {
    for rate in [
        8_000, 11_025, 22_050, 44_100, 47_999, 48_000, 192_001, 384_000,
    ] {
        let mut clock = HopClock::new(rate);
        let mut frames = 0_u64;
        for tick in 1..=36_000_u64 {
            frames += u64::from(clock.next_frames());
            assert_eq!(
                frames,
                (tick * u64::from(rate) + 5) / 10,
                "{rate} Hz, hop {tick}"
            );
        }
    }
}

#[test]
fn irregular_hops_use_the_actual_frames_in_each_overlapping_window() {
    let hops = [1103, 1102, 1103, 1103, 1102].map(|frames| LoudnessHop {
        energy: 100.,
        frames,
    });
    let a = 400. / 4411.;
    let b = 400. / 4410.;
    assert_eq!(window_lufs(&hops[..4]), lufs(a));
    assert_eq!(window_lufs(&hops[1..]), lufs(b));
    assert_eq!(integrated_lufs(&hops), lufs((a + b) / 2.));
    assert_eq!(window_lufs(&[]), f64::NEG_INFINITY);
}
