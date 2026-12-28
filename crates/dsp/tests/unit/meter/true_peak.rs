use super::*;

// Explicitly zero-stuff and filter each stage. No phase separation, tap
// folding or sharing of the optimized accumulation order.
fn interpolate(input: &[f64]) -> Vec<f64> {
    let taps = lowpass_taps();
    let mut out = vec![0.; 2 * input.len() + taps.len() - 2];
    for (i, &v) in input.iter().enumerate() {
        for (k, &tap) in taps.iter().enumerate() {
            out[2 * i + k] += 2. * v * tap;
        }
    }
    out
}

#[test]
fn folded_phases_match_both_fir_stages_through_the_tail() {
    let mut seed = 711_u32;
    let mut meter = TruePeakChannel::new(127);
    for n in [1, 2, 35, 36, 37, 71, 72, 73, 127, 128, 257] {
        for level in [0.9, f32::MAX * 0.9, 1e-31, 1e-7] {
            let input: Vec<_> = (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    level * (seed as i32 as f32 / 2147483648.)
                })
                .collect();
            let samples: Vec<_> = input.iter().copied().map(f64::from).collect();
            let expected = interpolate(&interpolate(&samples));
            let mut maximum = 0_f64;
            meter.reset();
            for (i, &sample) in input.iter().enumerate() {
                meter.add_block(&[sample]);
                for &v in &expected[4 * i..4 * i + 4] {
                    maximum = maximum.max(v.abs());
                }
                assert!((meter.true_peak() - maximum).abs() <= f64::from(level) * 3e-15);
            }
            for &v in &expected[4 * n..] {
                maximum = maximum.max(v.abs());
            }
            let whole = meter.flushed_true_peak();
            assert!((whole - maximum).abs() <= maximum * 3e-15);
            meter.reset();
            meter.add_block(&input);
            assert_eq!(meter.flushed_true_peak(), whole);
            meter.flush();
            assert_eq!(meter.true_peak(), whole);
            assert_eq!(meter.flushed_true_peak(), whole);
        }
    }
}

#[test]
fn integer_phase_is_an_exact_delay_and_all_phases_preserve_dc() {
    let phases = half_band();
    let mut impulse = [0.; HISTORY];
    for i in 0..HISTORY {
        impulse[i] = 1.;
        assert_eq!(
            phases.maxima(&impulse)[0],
            if i == HALF - 1 { 1. } else { 0. }
        );
        impulse[i] = 0.;
    }
    for gain in phases.maxima(&[1.; HISTORY]) {
        assert!((gain - 1.).abs() < 3e-15);
    }
}

#[test]
fn nonfinite_samples_are_silence_and_reset_clears_history() {
    let mut channel = TruePeakChannel::new(1);
    channel.add_block(&[f32::NAN, f32::INFINITY, -f32::INFINITY]);
    assert_eq!(channel.flushed_true_peak(), 0.);
    channel.add_block(&[1.]);
    let partial = channel.true_peak();
    assert!(partial < 1.);
    assert_eq!(channel.flushed_true_peak(), 1.);
    assert_eq!(channel.true_peak(), partial);
    channel.reset();
    assert_eq!(channel.flushed_true_peak(), 0.);
}
