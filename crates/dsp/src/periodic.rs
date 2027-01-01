//! Band-limited reads of a looped recording at any speed. A recording is stored as exact
//! Fourier truncations, one per third of an octave, each at least twice oversampled so that a
//! short kernel can read between samples. Built on the control thread; reads are RT-safe.

use crate::fft::Fft;
use crate::oscillator::LEVELS_PER_OCTAVE;
use crate::resample::{kaiser, sinc};
use core::f64::consts::PI;
use std::sync::OnceLock;

const TAPS: usize = 12;
const PHASES: usize = 256;
/// Samples stored per harmonic pair: twice what the highest harmonic needs.
const OVERSAMPLING: usize = 2;
/// Kaiser shape for a stop band that starts at three times the highest harmonic.
const BETA: f64 = 8.6;

type Kernel = [[f32; TAPS]; PHASES + 1];

fn kernel() -> &'static Kernel {
    static CACHE: OnceLock<Box<Kernel>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut rows = Box::new([[0.; TAPS]; PHASES + 1]);
        for (phase, row) in rows.iter_mut().enumerate() {
            let center = (TAPS / 2 - 1) as f64 + phase as f64 / PHASES as f64;
            let weights: [f64; TAPS] = core::array::from_fn(|tap| {
                let x = tap as f64 - center;
                sinc(x) * kaiser(x / (TAPS / 2) as f64, BETA)
            });
            let sum: f64 = weights.iter().sum();
            *row = weights.map(|w| (w / sum) as f32);
        }
        rows
    })
}

struct Level {
    /// The loop, wrapped around far enough for every read.
    samples: Vec<f32>,
    length: usize,
    harmonics: usize,
}

pub struct PeriodicSource {
    levels: Vec<Level>,
    length: f64,
    kernel: &'static Kernel,
}

impl PeriodicSource {
    /// Prepare one loop of `samples`. Any offset is removed.
    pub fn new(samples: &[f64]) -> Self {
        let n = samples.len();
        assert!(n >= 4);
        let partials = partials(samples);
        let mut levels: Vec<Level> = Vec::new();
        let mut fft = None;
        for k in 0.. {
            let scale = 2f64.powf(-(k as f64) / LEVELS_PER_OCTAVE as f64);
            let harmonics = (partials.len() as f64 * scale) as usize;
            if harmonics == 0 {
                break;
            }
            if levels.last().is_some_and(|l| l.harmonics == harmonics) {
                continue;
            }
            let length = (2 * OVERSAMPLING * harmonics).max(TAPS).next_power_of_two();
            if fft.as_ref().is_none_or(|f: &Fft| f.size() != length) {
                fft = Some(Fft::new(length));
            }
            let cycle = fft
                .as_ref()
                .expect("transform prepared above")
                .series(&partials[..harmonics]);
            let samples = (0..length + TAPS)
                .map(|i| cycle[(i + length + 1 - TAPS / 2) % length] as f32)
                .collect();
            levels.push(Level {
                samples,
                length,
                harmonics,
            });
        }
        Self {
            levels,
            length: n as f64,
            kernel: kernel(),
        }
    }

    /// Length of the recording in its own samples.
    pub fn length(&self) -> f64 {
        self.length
    }

    /// Richest level that stays below Nyquist while reading `step` recorded samples per output
    /// sample. `near` is the previous result, which usually still applies. Returns nothing
    /// when even the fundamental of the loop would alias.
    #[inline]
    pub fn select(&self, step: f64, near: usize) -> Option<usize> {
        let limit = 0.5 * self.length / step.abs();
        let fits = |level: &Level| (level.harmonics as f64) < limit;
        if self.levels.get(near).is_some_and(fits) && (near == 0 || !fits(&self.levels[near - 1])) {
            return Some(near);
        }
        let level = self.levels.partition_point(|level| !fits(level));
        (level < self.levels.len()).then_some(level)
    }

    /// Value at `position` loops from the start.
    #[inline]
    pub fn read(&self, level: usize, position: f64) -> f32 {
        let level = &self.levels[level];
        let x = (position - position.floor()) * level.length as f64;
        let i = (x as usize).min(level.length - 1);
        let Some(window) = level.samples[i..].first_chunk::<TAPS>() else {
            return 0.;
        };
        let row = (x - i as f64) as f32 * PHASES as f32;
        let r = (row as usize).min(PHASES - 1);
        let t = row - r as f32;
        let (a, b) = (&self.kernel[r], &self.kernel[r + 1]);
        // Four fixed lanes keep the order of summation the same in every build.
        let mut lanes = [0f32; 4];
        for start in (0..TAPS).step_by(4) {
            for (lane, sum) in lanes.iter_mut().enumerate() {
                let j = start + lane;
                *sum += window[j] * (a[j] + (b[j] - a[j]) * t);
            }
        }
        (lanes[0] + lanes[1]) + (lanes[2] + lanes[3])
    }
}

/// `(sine, cosine)` coefficients of every harmonic below the Nyquist bin of a real loop.
fn partials(samples: &[f64]) -> Vec<(f64, f64)> {
    let n = samples.len();
    let spectrum = transform(samples);
    let scale = 2. / n as f64;
    spectrum[1..n.div_ceil(2)]
        .iter()
        .map(|&(re, im)| (-im * scale, re * scale))
        .collect()
}

/// Discrete Fourier transform of any length, as a chirp convolution (Bluestein).
fn transform(samples: &[f64]) -> Vec<(f64, f64)> {
    let n = samples.len();
    if n.is_power_of_two() {
        let mut data: Vec<_> = samples.iter().map(|&x| (x, 0.)).collect();
        Fft::new(n).forward(&mut data);
        return data;
    }
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    // Reduce k² modulo 2n first, so that the angle keeps full precision.
    let chirp: Vec<(f64, f64)> = (0..n as u64)
        .map(|k| {
            let (sin, cos) = (PI * (k * k % (2 * n as u64)) as f64 / n as f64).sin_cos();
            (cos, -sin)
        })
        .collect();
    let size = (2 * n - 1).next_power_of_two();
    let fft = Fft::new(size);
    let mut signal = vec![(0., 0.); size];
    let mut filter = vec![(0., 0.); size];
    for (k, &(re, im)) in chirp.iter().enumerate() {
        signal[k] = (samples[k] * re, samples[k] * im);
        filter[k] = (re, -im);
        filter[(size - k) % size] = (re, -im);
    }
    fft.forward(&mut signal);
    fft.forward(&mut filter);
    for (a, b) in signal.iter_mut().zip(&filter) {
        // Conjugated on both sides, the forward transform inverts itself.
        let (re, im) = mul(*a, *b);
        *a = (re, -im);
    }
    fft.forward(&mut signal);
    let scale = 1. / size as f64;
    chirp
        .iter()
        .zip(&signal)
        .map(|(&c, &(re, im))| mul(c, (re * scale, -im * scale)))
        .collect()
}

/// Value of a recording between its samples, for control-thread analysis. Samples beyond the
/// ends repeat the nearest one.
pub fn interpolate(samples: &[f64], position: f64) -> f64 {
    const HALF: isize = 24;
    let base = position.floor();
    let last = samples.len() as isize - 1;
    (1 - HALF..=HALF)
        .map(|k| {
            let x = k as f64 - (position - base);
            let sample = samples[(base as isize + k).clamp(0, last) as usize];
            sample * sinc(x) * kaiser(x / HALF as f64, 8.)
        })
        .sum()
}

#[cfg(test)]
#[path = "../tests/unit/periodic.rs"]
mod tests;
