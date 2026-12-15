//! Analytic source cycles. Prepare builds band-limited mip tables from exact
//! Fourier partials; the UI may draw the source shape via [`cycle_value`].
use std::f64::consts::{PI, TAU};

pub fn cycle_value(kind: usize, phase: f64) -> f64 {
    let t = phase.rem_euclid(1.);
    let sine = |harmonic: f64| (TAU * t * harmonic).sin();
    match kind {
        1 => 2. * t - 1.,
        2 => {
            if t < 0.5 {
                1.
            } else {
                -1.
            }
        }
        3 => 4. * (t - 0.5).abs() - 1.,
        4 => (sine(1.) + 0.5 * sine(2.) + 0.25 * sine(4.)) / 1.75,
        5 => (0.5 * sine(1.) + 0.5 * sine(3.) + 0.3 * sine(5.) + 0.15 * sine(9.)) / 1.45,
        _ => sine(1.),
    }
    .clamp(-1., 1.)
}

/// Exact zero-DC Fourier partials `(sine, cosine)` for `1..=max_harmonics`
/// matching the polarity and phase of [`cycle_value`] without naive-sampling foldback.
pub fn cycle_partials(kind: usize, max_harmonics: usize) -> Vec<(f64, f64)> {
    let cap = max_harmonics.max(1);
    match kind {
        1 => (1..=cap).map(|h| (-2.0 / (PI * h as f64), 0.0)).collect(),
        2 => (1..=cap)
            .map(|h| {
                if h % 2 == 1 {
                    (4.0 / (PI * h as f64), 0.0)
                } else {
                    (0.0, 0.0)
                }
            })
            .collect(),
        3 => (1..=cap)
            .map(|h| {
                if h % 2 == 1 {
                    let n = h as f64;
                    (0.0, 8.0 / (PI * PI * n * n))
                } else {
                    (0.0, 0.0)
                }
            })
            .collect(),
        4 => vec![
            (1.0 / 1.75, 0.0),
            (0.5 / 1.75, 0.0),
            (0.0, 0.0),
            (0.25 / 1.75, 0.0),
        ],
        5 => vec![
            (0.5 / 1.45, 0.0),
            (0.0, 0.0),
            (0.5 / 1.45, 0.0),
            (0.0, 0.0),
            (0.3 / 1.45, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.15 / 1.45, 0.0),
        ],
        _ => vec![(1.0, 0.0)],
    }
}
