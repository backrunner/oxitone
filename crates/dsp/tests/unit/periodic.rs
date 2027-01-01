use super::*;
use core::f64::consts::TAU;

/// Deterministic loop with energy in every harmonic.
fn noise(n: usize) -> Vec<f64> {
    let mut seed = 7u32;
    (0..n)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(seed) / f64::from(u32::MAX) - 0.5
        })
        .collect()
}

fn series(partials: &[(f64, f64)], position: f64) -> f64 {
    partials
        .iter()
        .enumerate()
        .map(|(h, (s, c))| {
            let (sin, cos) = (TAU * (h + 1) as f64 * position).sin_cos();
            s * sin + c * cos
        })
        .sum()
}

#[test]
fn transforms_of_any_length_match_the_definition() {
    for n in [256, 257, 300, 1023] {
        let x = noise(n);
        let spectrum = transform(&x);
        for k in [0, 1, n / 3, n - 1] {
            let (mut re, mut im) = (0., 0.);
            for (i, v) in x.iter().enumerate() {
                let (sin, cos) = (-TAU * (i * k % n) as f64 / n as f64).sin_cos();
                re += v * cos;
                im += v * sin;
            }
            let (a, b) = spectrum[k];
            assert!((a - re).hypot(b - im) < 1e-10, "{n} bin {k}");
        }
    }
}

#[test]
fn reads_follow_the_exact_series_at_every_speed() {
    let x = noise(777);
    let source = PeriodicSource::new(&x);
    let all = partials(&x);
    let mut previous = usize::MAX;
    for step in [0.3, 1., 1.3, 2.9, 17., 200.] {
        let level = source.select(step, 0).unwrap();
        assert_eq!(source.select(step, level), Some(level));
        let harmonics = source.levels[level].harmonics;
        assert!(harmonics < previous || step <= 1.);
        previous = harmonics;
        // Everything that fits below Nyquist is kept, down to a third of an octave.
        let limit = 0.5 * 777. / step;
        assert!((harmonics as f64) < limit);
        assert!(step < 1. || harmonics as f64 > limit * 0.79 - 1.);
        let (mut error, mut total) = (0., 0.);
        for i in 0..400 {
            let position = i as f64 * 0.01237 - 1.;
            let exact = series(&all[..harmonics], position);
            error += (f64::from(source.read(level, position)) - exact).powi(2);
            total += exact * exact;
        }
        let db = 10. * f64::log10(error / total);
        println!("step {step}: {db:.1} dB");
        assert!(db < -80., "step {step}: {db:.1} dB");
    }
    assert_eq!(source.select(400., 0), None);
}

#[test]
fn reads_wrap_without_a_seam() {
    let source = PeriodicSource::new(&noise(300));
    for position in [0., 1. - 1e-12, 1., -1e-18, 5.5] {
        let wrapped = source.read(0, position + 1.);
        assert!((source.read(0, position) - wrapped).abs() < 1e-5);
    }
}

#[test]
fn interpolation_recovers_values_between_samples() {
    let tone = |x: f64| (TAU * 0.3 * x).sin();
    let samples: Vec<f64> = (0..200).map(|i| tone(i as f64)).collect();
    for x in [60.25, 99.5, 120.9] {
        assert!((interpolate(&samples, x) - tone(x)).abs() < 1e-4);
    }
    assert!((interpolate(&samples, 42.) - samples[42]).abs() < 1e-12);
    assert!(interpolate(&samples, 199.).is_finite());
}
