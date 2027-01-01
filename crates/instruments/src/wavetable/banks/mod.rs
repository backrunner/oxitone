//! Analytic, sample-free wavetable banks with eight bandlimited frames apiece.
mod cycles;
mod timbres;

use super::instance::{TABLE_LEN, TABLE_LEVELS};
pub use cycles::{cycle_partials, cycle_value};
use oxitone_dsp::oscillator::Wavetable;
use std::f64::consts::PI;

pub const FRAMES: usize = 8;
pub const BANK_LABELS: [&str; 29] = [
    "Pair",
    "Analog",
    "Digital",
    "Vowel",
    "PWM",
    "FM Metallic",
    "Hard Sync",
    "Acid Reso",
    "Growl",
    "Hypersaw",
    "Glass Bell",
    "Drawbar",
    "Wavefold",
    "Felt Tine",
    "Reed Stack",
    "Clav Wire",
    "Wood Pipe",
    "Velvet Sub",
    "Hollow Tube",
    "Iron Comb",
    "Snarl",
    "Laser Sync",
    "Pin Bell",
    "Nylon Pick",
    "Brass Fan",
    "Silk String",
    "Air Choir",
    "Prism",
    "Bit Stair",
];
pub const BANKS: usize = BANK_LABELS.len() - 1;

fn bank_partial(bank: usize, h: usize, t: f64) -> (f64, f64) {
    let n = h as f64;
    match bank {
        1 => {
            // Sine -> saw -> narrow pulse; retain a firm fundamental.
            let saw = 0.64 / n;
            let pulse = 1.27 * (PI * n * (0.5 - t * 0.38)).sin() / n;
            let rich = saw * (1. - t) + pulse * t;
            (
                if h == 1 {
                    0.85
                } else {
                    rich * (t * 2.).min(1.)
                },
                0.,
            )
        }
        2 => {
            // Moving harmonic comb, useful for metallic/FM bass carriers.
            let comb = (n * (0.18 + t * 0.6) * PI).cos().powi(4);
            let amp = if h == 1 {
                0.65
            } else {
                (0.12 + comb * 0.88) / n.sqrt() * 0.22
            };
            (amp, 0.)
        }
        3 => {
            // Two harmonic formants sweep through vowel-like spectra.
            let f1 = 2. + t * 7.;
            let f2 = 12. - t * 5.;
            let amp = if h == 1 {
                0.5
            } else {
                0.55 * (-((n - f1) / 1.4).powi(2)).exp() + 0.3 * (-((n - f2) / 2.).powi(2)).exp()
            };
            (amp, 0.)
        }
        4 => {
            // PWM: 50% square sweeping down to a biting 6% narrow pulse.
            let duty = 0.50 - t * 0.44;
            ((PI * n * duty).sin() / n, 0.)
        }
        5 => {
            // FM Metallic: carrier + sideband comb sweeping harmonic/clangorous ratios.
            if h == 1 {
                (0.75, 0.)
            } else {
                let index = 0.35 + t * 3.4;
                let side = ((n * (0.5 + t * 0.25) * PI).cos() * (index / n.powf(0.65))).sin();
                (side * 0.55 / n.sqrt(), 0.)
            }
        }
        6 => {
            // Hard Sync: slave pitch sweep across harmonics with sync envelope skirts.
            let sync = 1.0 + t * 4.5;
            let width = 0.8 + 0.35 * sync;
            let env = (-((n - sync) / width).powi(2)).exp();
            let ratio = PI * n / sync;
            let sinc = if ratio.abs() < 1e-6 {
                1.0
            } else {
                ratio.sin() / ratio
            };
            let amp = (env * 0.9 + 0.18 / n) * (0.65 + 0.35 * sinc.abs());
            (if h == 1 { amp.max(0.4) } else { amp }, 0.)
        }
        7 => {
            // Acid Reso: 303-like saw sculpted by a sweeping resonant peak and phase twist.
            let res_h = 2.0 + t * 20.0;
            let q = (-((n - res_h) / (0.9 + res_h * 0.08)).powi(2)).exp();
            let base = 0.45 / n + 0.85 * q / n.powf(0.35);
            let quad = 0.35 * q * ((n - res_h) * 0.8).atan() / n.sqrt();
            (base, quad)
        }
        8 => {
            // Growl: triple-formant neuro/talking bass over odd-biased grit.
            let f1 = 2.0 + t * 4.5;
            let f2 = 11.0 - t * 5.0;
            let f3 = 18.0 + t * 8.0;
            let g1 = (-((n - f1) / 1.3).powi(2)).exp();
            let g2 = (-((n - f2) / 1.8).powi(2)).exp();
            let g3 = (-((n - f3) / 2.6).powi(2)).exp();
            let grit = if h % 2 == 1 { 1.0 } else { 0.45 };
            let amp = if h == 1 {
                0.55
            } else {
                grit * (g1 + 0.7 * g2 + 0.45 * g3) * 0.55
            };
            (amp, 0.)
        }
        9 => {
            // Hypersaw Cluster: phase-dispersed bright saw partials using sin + cos.
            let amp =
                (1.0 / n.powf(0.88)) * (0.65 + 0.35 * (n * (0.31 + t * 0.9) * PI).cos().powi(2));
            let theta = t * 2.4 * (n * 0.73).sin() + 0.17 * n * t;
            (amp * theta.cos(), amp * theta.sin())
        }
        10 => {
            // Glass Bell: crystalline inharmonic-spaced overtone shimmer.
            if h == 1 {
                (0.7, 0.)
            } else {
                #[expect(
                    clippy::approx_constant,
                    reason = "Glass Bell uses a fixed six-decimal ratio for reproducible partials"
                )]
                const BELL_RATIO: f64 = 1.618034;
                let cluster = (n * BELL_RATIO * PI + t * 2.1).cos().powi(6);
                let amp = cluster * 0.7 / n.powf(0.75 - 0.25 * t) + 0.08 / n;
                (amp, 0.)
            }
        }
        11 => {
            // Drawbar Organ: 9 classic tonewheel bars interpolating smooth registrations.
            const BARS: [usize; 9] = [1, 2, 3, 4, 6, 8, 10, 12, 16];
            const WARM: [f64; 9] = [1.0, 0.9, 0.85, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            const GOSPEL: [f64; 9] = [1.0, 0.0, 0.9, 0.4, 0.0, 0.6, 0.0, 0.25, 0.35];
            const FULL: [f64; 9] = [1.0, 0.9, 0.85, 0.8, 0.7, 0.75, 0.6, 0.65, 0.7];
            let amp = BARS.iter().position(|&bar| bar == h).map_or(0.0, |idx| {
                if t < 0.5 {
                    let u = t * 2.0;
                    WARM[idx] * (1. - u) + GOSPEL[idx] * u
                } else {
                    let u = (t - 0.5) * 2.0;
                    GOSPEL[idx] * (1. - u) + FULL[idx] * u
                }
            });
            (amp, 0.)
        }
        12 => {
            // Fold Sine: West-Coast wavefolder sweep with alternating-sign odd lobes.
            let drive = 1.0 + t * 5.2;
            if h % 2 == 1 {
                let sign = if ((h - 1) / 2).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                let amp = sign * (drive * 0.85 * (n * 0.42).cos()).sin() / n.powf(0.65);
                (if h == 1 { 0.75 + 0.2 * (1. - t) } else { amp }, 0.)
            } else {
                (0.18 * t * (drive * 0.4 * n).sin() / n.powf(0.8), 0.)
            }
        }
        _ => timbres::partial(bank, h, t),
    }
}

/// Harmonics that set the gain of a bank frame. Those above only extend low notes, whose
/// spectrum would otherwise stop well inside the audible range.
const SCALE_HARMONICS: usize = 128;
/// Trailing harmonics whose combined energy stays below this share of the frame are dropped,
/// so naturally dark frames keep sharing their mip tables.
const NEGLIGIBLE_ENERGY: f64 = 1e-12;

fn bank_table(partial: impl Fn(usize) -> (f64, f64), sample_rate: f64) -> Wavetable {
    let mut partials: Vec<_> = (1..=TABLE_LEN / 2).map(partial).collect();
    let energy = |&(s, c): &(f64, f64)| s * s + c * c;
    let limit = partials.iter().map(energy).sum::<f64>() * NEGLIGIBLE_ENERGY;
    let mut tail = 0.;
    while let Some(last) = partials.last() {
        tail += energy(last);
        if tail > limit {
            break;
        }
        partials.pop();
    }
    Wavetable::from_scaled_partials(
        &partials,
        SCALE_HARMONICS,
        TABLE_LEN,
        TABLE_LEVELS,
        sample_rate,
    )
}

pub fn build(sample_rate: f64) -> Vec<Wavetable> {
    let mut tables = Vec::with_capacity(BANKS * FRAMES + 2);
    for bank in 1..=BANKS {
        for frame in 0..FRAMES {
            let t = frame as f64 / (FRAMES - 1) as f64;
            tables.push(bank_table(|h| bank_partial(bank, h, t), sample_rate));
        }
    }
    // Sub pulse (25% duty) and rounded square, with no DC component.
    tables.push(bank_table(
        |h| (0., 4. / PI * (PI * h as f64 * 0.25).sin() / h as f64),
        sample_rate,
    ));
    tables.push(bank_table(
        |h| (if h % 2 == 1 { (h as f64).powi(-3) } else { 0. }, 0.),
        sample_rate,
    ));
    tables
}

pub fn pair(bank: usize, position: f32) -> (usize, usize, f32) {
    let p = position.clamp(0., 1.) * (FRAMES - 1) as f32;
    let index = (p as usize).min(FRAMES - 2);
    let start = 6 + (bank - 1).min(BANKS - 1) * FRAMES;
    (start + index, start + index + 1, p - index as f32)
}

pub fn sub_table(wave: usize) -> usize {
    match wave {
        1 => 3,
        2 => 1,
        3 => 2,
        4 => 6 + BANKS * FRAMES,
        5 => 6 + BANKS * FRAMES + 1,
        _ => 0,
    }
}
