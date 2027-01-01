//! Oscillators: band-limited-ish basic waveforms (PolyBLEP saw/square) and
//! mip-mapped wavetable reading. Phase accumulators are `f64`; mip level
//! selection happens in `prepare` so `process`/`next` only read preallocated
//! tables (02-domain-spec.md §WavetableSynth). RT-safe after construction.

use core::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Saw,
    Square,
    Triangle,
}

/// PolyBLEP residual for a discontinuity at phase 0; `dt` is phase increment.
fn poly_blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let u = t / dt;
        2.0 * u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        u * u + 2.0 * u + 1.0
    } else {
        0.0
    }
}

fn sample_waveform(wf: Waveform, phase: f64, dt: f64) -> f64 {
    match wf {
        Waveform::Sine => (phase * TAU).sin(),
        Waveform::Saw => 2.0 * phase - 1.0 - poly_blep(phase, dt),
        Waveform::Square => {
            let naive = if phase < 0.5 { 1.0 } else { -1.0 };
            naive + poly_blep(phase, dt) - poly_blep((phase + 0.5).fract(), dt)
        }
        Waveform::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
    }
}

/// Single oscillator with an `f64` phase accumulator in cycles. RT-safe.
pub struct Oscillator {
    phase: f64,
}

impl Oscillator {
    pub fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn set_phase(&mut self, phase: f64) {
        self.phase = phase.rem_euclid(1.0);
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    #[inline]
    fn advance(&mut self, freq_hz: f64, sample_rate: f64) -> f64 {
        let dt = freq_hz / sample_rate;
        let phase = self.phase;
        self.phase = (self.phase + dt).rem_euclid(1.0);
        phase
    }

    /// One sample at constant frequency. RT-safe.
    #[inline]
    pub fn next(&mut self, wf: Waveform, freq_hz: f64, sample_rate: f64) -> f32 {
        let dt = (freq_hz / sample_rate).min(0.5);
        let phase = self.advance(freq_hz, sample_rate);
        sample_waveform(wf, phase, dt) as f32
    }

    /// Fill `out` at constant frequency. RT-safe.
    pub fn render(&mut self, wf: Waveform, freq_hz: f64, sample_rate: f64, out: &mut [f32]) {
        for x in out.iter_mut() {
            *x = self.next(wf, freq_hz, sample_rate);
        }
    }
}

impl Default for Oscillator {
    fn default() -> Self {
        Self::new()
    }
}

/// Mip levels per octave. Octave-spaced levels can leave the top harmonic as low as half of
/// Nyquist, which removes everything above 12 kHz at 48 kHz for some pitches. A third of an
/// octave keeps it above 0.79 × Nyquist for every pitch.
pub const LEVELS_PER_OCTAVE: usize = 3;

/// Harmonics kept by mip level `level` of an `n`-sample cycle.
fn level_harmonics(n: usize, level: usize) -> usize {
    let scale = 2f64.powf(-(level as f64) / LEVELS_PER_OCTAVE as f64);
    (((n / 2) as f64 * scale).floor() as usize).max(1)
}

/// Band-limited wavetable with precomputed mip levels. Level k keeps
/// harmonics `1..=(N / 2) / 2^(k / 3)`; each table carries guard samples so reads never
/// branch on the table edge. Levels that keep the same harmonics share one table.
pub struct Wavetable {
    tables: Vec<Cycle>,
    /// Table index and harmonic count of each level.
    levels: Vec<(usize, usize)>,
    table_len: usize,
    sample_rate: f64,
}

impl Wavetable {
    /// Prepare an analytic Fourier series without an O(N²) DFT. Coefficients are
    /// (sine, cosine), ordered by harmonic starting at one; DC is always zero.
    pub fn from_partials(
        partials: &[(f64, f64)],
        n: usize,
        level_count: usize,
        sample_rate: f64,
    ) -> Self {
        assert!(n >= 4 && level_count > 0);
        let mut sums: Vec<(Vec<f32>, usize)> = Vec::new();
        let mut levels: Vec<(usize, usize)> = Vec::with_capacity(level_count);
        // Accumulate each harmonic just once. A snapshot after each cutoff
        // preserves the exact summation order of independently built tables.
        let mut partial_sum = vec![0f32; n];
        let mut first = 0;
        for k in (0..level_count).rev() {
            let harmonics = level_harmonics(n, k);
            let kept = harmonics.min(partials.len());
            if levels
                .last()
                .is_some_and(|&(_, h)| h.min(partials.len()) == kept)
            {
                levels.push((sums.len() - 1, harmonics));
                continue;
            }
            for (index, &(s, c)) in partials.iter().enumerate().take(kept).skip(first) {
                let angle = TAU * (index + 1) as f64 / n as f64;
                let (step_sin, step_cos) = angle.sin_cos();
                let (mut sin, mut cos) = (0., 1.);
                for value in &mut partial_sum {
                    *value += (s * sin + c * cos) as f32;
                    (sin, cos) = (
                        sin * step_cos + cos * step_sin,
                        cos * step_cos - sin * step_sin,
                    );
                }
            }
            first = kept;
            levels.push((sums.len(), harmonics));
            sums.push((partial_sum.clone(), kept));
        }
        levels.reverse();
        let peak = partial_sum.iter().fold(0f32, |p, x| p.max(x.abs())).max(1.);
        let tables = sums
            .into_iter()
            .map(|(mut cycle, kept)| {
                for value in &mut cycle {
                    *value /= peak;
                }
                Cycle::new(&cycle, partials[..kept].iter().map(|(s, c)| s * s + c * c))
            })
            .collect();
        Self {
            tables,
            levels,
            table_len: n,
            sample_rate,
        }
    }
    /// Build mip levels from one cycle of `base`. Prepare-time only: the
    /// DFT and all truncated inverse series share one cycle of twiddles.
    pub fn new(base: &[f32], level_count: usize, sample_rate: f64) -> Self {
        let n = base.len();
        assert!(n >= 4, "wavetable needs at least 4 samples");
        let levels_count = level_count.max(1);
        let twiddles: Vec<_> = (0..n)
            .map(|i| (TAU * i as f64 / n as f64).sin_cos())
            .collect();
        let mut re = vec![0.0f64; n / 2 + 1];
        let mut im = vec![0.0f64; n / 2 + 1];
        for (h, (re_h, im_h)) in re.iter_mut().zip(im.iter_mut()).enumerate() {
            for (i, &x) in base.iter().enumerate() {
                let (sin, cos) = twiddles[h * i % n];
                *re_h += x as f64 * cos;
                *im_h -= x as f64 * sin;
            }
        }
        let mut tables: Vec<Cycle> = Vec::new();
        let mut levels: Vec<(usize, usize)> = Vec::with_capacity(levels_count);
        for k in 0..levels_count {
            let hmax = level_harmonics(n, k);
            if levels.last().is_some_and(|&(_, h)| h == hmax) {
                levels.push((tables.len() - 1, hmax));
                continue;
            }
            let mut cycle = Vec::with_capacity(n);
            for i in 0..n {
                let mut v = re[0] / n as f64;
                for h in 1..=hmax {
                    let (sin, cos) = twiddles[h * i % n];
                    // The Nyquist bin of an even-length cycle has no conjugate partner.
                    let scale = if h * 2 == n { 1. } else { 2. };
                    v += scale / n as f64 * (re[h] * cos - im[h] * sin);
                }
                cycle.push(v as f32);
            }
            levels.push((tables.len(), hmax));
            let energies = (1..=hmax).map(|h| re[h] * re[h] + im[h] * im[h]);
            tables.push(Cycle::new(&cycle, energies));
        }
        Self {
            tables,
            levels,
            table_len: n,
            sample_rate,
        }
    }

    /// Smallest mip level whose top harmonic stays below Nyquist at
    /// `freq_hz`. Called from `prepare`, never per sample.
    pub fn select_level(&self, freq_hz: f64) -> usize {
        let nyquist = self.sample_rate / 2.0;
        self.levels
            .partition_point(|&(_, harmonics)| harmonics as f64 * freq_hz >= nyquist)
            .min(self.levels.len() - 1)
    }

    /// One cycle at `level`, followed by its first sample.
    pub fn level_table(&self, level: usize) -> &[f32] {
        self.cycle(level).samples()
    }

    #[inline(always)]
    fn cycle(&self, level: usize) -> &Cycle {
        &self.tables[self.levels[level.min(self.levels.len() - 1)].0]
    }

    /// Harmonics kept by `level`.
    pub fn level_harmonics(&self, level: usize) -> usize {
        self.levels[level.min(self.levels.len() - 1)].1
    }

    pub fn level_count(&self) -> usize {
        self.levels.len()
    }
}

#[path = "oscillator_cycle.rs"]
mod cycle;
#[path = "oscillator_reader.rs"]
mod reader;
#[path = "oscillator_warp.rs"]
mod warp;
use cycle::Cycle;
pub use reader::WavetableReader;

#[cfg(test)]
#[path = "../tests/unit/oscillator.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/oscillator_fidelity.rs"]
mod fidelity_tests;
