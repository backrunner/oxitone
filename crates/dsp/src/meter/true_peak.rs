//! Mono true-peak detector using the mixer's two cascaded half-band filters.
//! Coefficients, history and the phase sums stay in f64. No intermediate
//! oversampled PCM is needed, even for peaks outside the float32 range.

use std::sync::OnceLock;

use crate::oversample::{lowpass_taps, TAPS};

// The first filter is zero-stuffed to 4x, then convolved with the second.
// The composite FIR has 3 * (TAPS - 1) + 1 taps at 4x.
const HISTORY: usize = 3 * (TAPS - 1) / 4;
const HALF: usize = HISTORY / 2;
const _: () = assert!(HALF.is_multiple_of(4));

struct Phases {
    even: [f64; HALF],
    odd: [f64; HALF],
    midpoint: [f64; HALF],
}

impl Phases {
    fn new() -> Self {
        let taps = lowpass_taps();
        let mut impulse = [0.; 4 * HISTORY + 1];
        for (i, &a) in taps.iter().enumerate() {
            for (j, &b) in taps.iter().enumerate() {
                impulse[2 * i + j] += a * b;
            }
        }

        // Each 2x stage has gain 2. Quarter and three-quarter phases are
        // mirror images, so store their even and odd parts at half gain.
        Self {
            even: std::array::from_fn(|i| 2. * (impulse[4 * i + 1] + impulse[4 * i + 3])),
            odd: std::array::from_fn(|i| 2. * (impulse[4 * i + 1] - impulse[4 * i + 3])),
            midpoint: std::array::from_fn(|i| 4. * impulse[4 * i + 2]),
        }
    }

    #[inline]
    fn peak(&self, x: &[f64; HISTORY]) -> f64 {
        let mut even = [0.; 4];
        let mut odd = [0.; 4];
        let mut midpoint = [0.; 4];
        for group in 0..HALF / 4 {
            for lane in 0..4 {
                let i = 4 * group + lane;
                let sum = x[i] + x[HISTORY - 1 - i];
                let diff = x[i] - x[HISTORY - 1 - i];
                even[lane] += sum * self.even[i];
                odd[lane] += diff * self.odd[i];
                midpoint[lane] += sum * self.midpoint[i];
            }
        }
        // max(|e + o|, |e - o|) = |e| + |o|. The integer phase is a pure delay.
        let magnitude = |a: [f64; 4]| ((a[0] + a[1]) + (a[2] + a[3])).abs();
        let quarters = magnitude(even) + magnitude(odd);
        quarters.max(magnitude(midpoint)).max(x[HALF - 1].abs())
    }

    fn fold(&self, extended: &[f64], mut peak: f64) -> f64 {
        for window in extended[1..].array_windows::<HISTORY>() {
            peak = peak.max(self.peak(window));
        }
        peak
    }
}

/// Running 4x peak of one channel. Prepare on the control thread.
/// Block processing, queries and reset use only preallocated storage.
pub struct TruePeakChannel {
    phases: &'static Phases,
    extended: Vec<f64>,
    peak: f64,
}

impl TruePeakChannel {
    pub fn new(max_block: usize) -> Self {
        static PHASES: OnceLock<Phases> = OnceLock::new();
        Self {
            phases: PHASES.get_or_init(Phases::new),
            extended: vec![0.; HISTORY + max_block.max(1)],
            peak: 0.,
        }
    }

    pub fn reset(&mut self) {
        self.extended[..HISTORY].fill(0.);
        self.peak = 0.;
    }

    pub fn add_block(&mut self, input: &[f32]) {
        for chunk in input.chunks(self.extended.len() - HISTORY) {
            let end = HISTORY + chunk.len();
            for (v, &x) in self.extended[HISTORY..end].iter_mut().zip(chunk) {
                *v = if x.is_finite() { f64::from(x) } else { 0. };
            }
            self.peak = self.phases.fold(&self.extended[..end], self.peak);
            self.extended.copy_within(chunk.len()..end, 0);
        }
    }

    pub fn true_peak(&self) -> f64 {
        self.peak
    }

    /// Include the trailing filter response without consuming the history.
    pub fn flushed_true_peak(&self) -> f64 {
        let mut tail = [0.; 2 * HISTORY];
        tail[..HISTORY].copy_from_slice(&self.extended[..HISTORY]);
        self.phases.fold(&tail, self.peak)
    }

    pub fn flush(&mut self) {
        self.peak = self.flushed_true_peak();
        self.extended[..HISTORY].fill(0.);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/meter/true_peak.rs"]
mod tests;
