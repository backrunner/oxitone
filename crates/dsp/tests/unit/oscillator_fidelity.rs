//! Wavetable reads measured against exact harmonic sums, and the spectrum of warped cycles.
use super::*;

const RATE: f64 = 48_000.;

fn saw(harmonics: usize) -> Wavetable {
    let partials: Vec<_> = (1..=harmonics).map(|h| (1. / h as f64, 0.)).collect();
    Wavetable::from_partials(&partials, 2048, 10 * LEVELS_PER_OCTAVE + 1, RATE)
}

fn db(ratio: f64) -> f64 {
    10. * ratio.max(1e-30).log10()
}

/// Error energy of a played saw against the sum of the harmonics its mip level keeps, for the
/// reader and for plain two-point interpolation of the same table.
fn read_errors_db(midi: i32) -> (f64, f64) {
    let table = saw(1024);
    let hz = 440. * 2f64.powf(f64::from(midi - 69) / 12.);
    let mut reader = WavetableReader::new();
    reader.prepare(&table, hz);
    let harmonics = table.level_harmonics(reader.level);
    let series = |phase: f64| -> f64 {
        (1..=harmonics)
            .map(|h| (TAU * h as f64 * phase).sin() / h as f64)
            .sum()
    };
    // Sample 300 of the table sits exactly on the series, which gives the table's normalization.
    let samples = table.level_table(reader.level);
    let scale = f64::from(samples[300]) / series(300. / 2048.);
    let (mut error, mut linear_error, mut total) = (0., 0., 0.);
    for _ in 0..1500 {
        let phase = reader.phase();
        let exact = series(phase) * scale;
        let (i, frac) = ((phase * 2048.) as usize, (phase * 2048.).fract());
        let linear = f64::from(samples[i]) + f64::from(samples[i + 1] - samples[i]) * frac;
        error += (f64::from(reader.next(&table, hz)) - exact).powi(2);
        linear_error += (linear - exact).powi(2);
        total += exact * exact;
    }
    (db(error / total), db(linear_error / total))
}

#[test]
fn bass_notes_stay_clean_where_harmonics_crowd_the_table() {
    for (midi, limit, gain) in [
        (24, -55., 15.),
        (33, -80., 30.),
        (36, -85., 30.),
        (60, -90., 20.),
    ] {
        let (error, linear) = read_errors_db(midi);
        println!("MIDI {midi}: {error:.1} dB, two-point {linear:.1} dB");
        assert!(error < limit, "MIDI {midi}: {error:.1} dB");
        assert!(
            error < linear - gain,
            "MIDI {midi}: {error:.1} dB, two-point {linear:.1} dB"
        );
    }
}

#[test]
fn soft_cycles_keep_the_two_point_read() {
    let sine = Wavetable::from_partials(&[(1., 0.)], 2048, 31, RATE);
    let samples = sine.level_table(0);
    assert_eq!(samples.len(), 2049);
    assert_eq!(samples[0], samples[2048]);
    let halfway = samples[300] + (samples[301] - samples[300]) * 0.5;
    assert_eq!(sine.cycle(0).read(300, 0.5), halfway);
    // Every read stays in bounds up to the last fraction of the cycle.
    let bright = saw(1024);
    assert!(bright.cycle(0).read(2047, 0.999).is_finite());
    assert!((bright.cycle(0).read(700, 0.) - bright.level_table(0)[700]).abs() < 1e-6);
}

const N: usize = 4096;

fn spectrum_db(table: &Wavetable, cycles: usize, stages: [(usize, f32); 2]) -> (f64, f64) {
    let inc = cycles as f64 / N as f64;
    let mut reader = WavetableReader::new();
    reader.prepare(table, inc * RATE * 8.);
    let x: Vec<f64> = (0..N)
        .map(|_| f64::from(reader.next_chain(table, table, 0., inc, stages, 0.)))
        .collect();
    levels_db(&x, cycles)
}

/// For `N` samples holding `cycles` whole cycles: energy between the harmonics, and the
/// offset, both relative to the signal.
fn levels_db(x: &[f64], cycles: usize) -> (f64, f64) {
    let mean = x.iter().sum::<f64>() / N as f64;
    let total = x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / N as f64;
    let harmonic: f64 = (1..)
        .map(|h| h * cycles)
        .take_while(|&bin| bin < N / 2)
        .map(|bin| {
            let (mut re, mut im) = (0., 0.);
            for (n, v) in x.iter().enumerate() {
                let (sin, cos) = (TAU * (bin * n % N) as f64 / N as f64).sin_cos();
                re += v * cos;
                im += v * sin;
            }
            2. * (re * re + im * im) / (N * N) as f64
        })
        .sum();
    (db((total - harmonic) / total), db(mean * mean / total))
}

/// The same warp with sharp corners and no offset correction, as a reference.
fn sharp_warp_db(table: &Wavetable, cycles: usize, amount: f64) -> f64 {
    let pivot = 0.5 - 0.45 * amount;
    let inc = cycles as f64 / N as f64;
    let mut reader = WavetableReader::new();
    reader.prepare(table, inc * RATE * 8.);
    let level = table.cycle(reader.level);
    let x: Vec<f64> = (0..N)
        .map(|n| {
            let u = (n as f64 * inc).fract();
            let p = if u < pivot {
                u * 0.5 / pivot
            } else {
                0.5 + (u - pivot) * 0.5 / (1. - pivot)
            };
            let pos = p.fract() * 2048.;
            f64::from(level.read(pos as usize, pos.fract() as f32))
        })
        .collect();
    levels_db(&x, cycles).0
}

#[test]
fn asymmetric_warp_adds_neither_aliases_nor_an_offset() {
    let table = saw(1024);
    // About C4 and C6.
    for (cycles, limit) in [(23, -66.), (91, -60.)] {
        for amount in [0.24, 0.35, 0.6] {
            let (aliases, offset) = spectrum_db(&table, cycles, [(2, amount as f32), (0, 0.)]);
            let sharp = sharp_warp_db(&table, cycles, amount);
            println!("{cycles} @ {amount}: {aliases:.1} dB, sharp {sharp:.1}, offset {offset:.1}");
            assert!(aliases < limit, "{cycles} @ {amount}: {aliases:.1} dB");
            assert!(
                aliases < sharp - 15.,
                "{cycles} @ {amount}: {aliases:.1}, sharp {sharp:.1}"
            );
            assert!(offset < -42., "{cycles} @ {amount}: offset {offset:.1} dB");
        }
    }
}

#[test]
fn chained_asymmetric_warps_stay_centred() {
    let table = saw(1024);
    for stages in [
        [(2, 0.4), (3, 0.18)],
        [(3, 0.3), (2, 0.4)],
        [(1, 0.5), (2, 0.4)],
        [(2, 0.4), (1, 0.5)],
        [(2, 0.4), (2, 0.4)],
    ] {
        let (_, offset) = spectrum_db(&table, 23, stages);
        assert!(offset < -20., "{stages:?}: offset {offset:.1} dB");
    }
}

#[test]
fn asymmetric_warp_fades_in_from_the_plain_cycle() {
    let table = saw(64);
    let read = |amount: f32| {
        let mut reader = WavetableReader::new();
        reader.prepare(&table, 2000.);
        (0..512)
            .map(|_| reader.next_warped(&table, &table, 0., 440., 2, amount, 0.))
            .collect::<Vec<_>>()
    };
    let largest = read(0.)
        .iter()
        .zip(read(1e-4))
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    assert!(largest < 2e-3, "jump of {largest} when the warp opens");
}
