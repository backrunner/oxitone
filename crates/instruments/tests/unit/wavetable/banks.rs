//! Harmonic content of the factory bank tables.
use super::banks::{build, FRAMES};
use oxitone_dsp::oscillator::Wavetable;
use std::f64::consts::TAU;

const RATE: f64 = 48_000.;

fn frame(tables: &[Wavetable], bank: usize, frame: usize) -> &Wavetable {
    &tables[(bank - 1) * FRAMES + frame]
}

/// Amplitude of one harmonic in the brightest level.
fn harmonic(table: &Wavetable, h: usize) -> f64 {
    let cycle = &table.level_table(0)[..2048];
    let (mut re, mut im) = (0., 0.);
    for (i, &x) in cycle.iter().enumerate() {
        let (sin, cos) = (TAU * (h * i % 2048) as f64 / 2048.).sin_cos();
        re += f64::from(x) * cos;
        im += f64::from(x) * sin;
    }
    re.hypot(im) / 1024.
}

#[test]
fn bright_banks_reach_past_the_first_128_harmonics() {
    let tables = build(RATE);
    // Analog, Digital, PWM and Silk String continue their own slope instead of stopping.
    for (bank, slope) in [(1, 1.), (2, 0.5), (4, 1.), (25, 0.94)] {
        let band = |from: usize, to: usize| {
            let table = frame(&tables, bank, FRAMES - 1);
            let power: f64 = (from..to).map(|h| harmonic(table, h).powi(2)).sum();
            (power / (to - from) as f64).sqrt()
        };
        let drop = 20. * (band(512, 768) / band(64, 96)).log10();
        let expected = -20. * slope * 8f64.log10();
        assert!(
            (drop - expected).abs() < 1.5,
            "bank {bank}: {drop:.1} dB over three octaves, expected {expected:.1}"
        );
    }
}

#[test]
fn harmonics_above_128_leave_the_level_of_the_others_alone() {
    let tables = build(RATE);
    // PWM frame 0 is a 50% square: harmonic h is sin(πh/2) / h, scaled by its 128-harmonic peak.
    let partials: Vec<_> = (1..=128usize)
        .map(|h| ((h as f64 * TAU / 4.).sin() / h as f64, 0.))
        .collect();
    let short = Wavetable::from_partials(&partials, 2048, 31, RATE);
    let square = frame(&tables, 4, 0);
    for h in [1, 3, 31, 127] {
        let (long, reference) = (harmonic(square, h), harmonic(&short, h));
        assert!((long / reference - 1.).abs() < 1e-4, "harmonic {h}");
    }
}

#[test]
fn naturally_dark_frames_share_their_bright_levels() {
    let tables = build(RATE);
    for bank in [8, 11, 17] {
        let table = frame(&tables, bank, 0);
        assert!(std::ptr::eq(table.level_table(0), table.level_table(12)));
    }
}
