//! Mono true-peak detector using the mixer's two cascaded half-band filters.
//! Coefficients, history and the phase sums stay in f64. No intermediate
//! oversampled PCM is needed, even for peaks outside the float32 range.

use std::sync::OnceLock;

use super::phase_bank::PhaseBank;
use crate::oversample::{lowpass_taps, TAPS};

// The first filter is zero-stuffed to 4x, then convolved with the second.
// The composite FIR has 3 * (TAPS - 1) + 1 taps at 4x.
const HISTORY: usize = 3 * (TAPS - 1) / 4;
const HALF: usize = HISTORY / 2;

fn half_band() -> PhaseBank<HALF> {
    let taps = lowpass_taps();
    let mut impulse = [0.; 4 * HISTORY + 1];
    for (i, &a) in taps.iter().enumerate() {
        for (j, &b) in taps.iter().enumerate() {
            impulse[2 * i + j] += a * b;
        }
    }
    // Both stages have gain 2. The quarter phases are reversed when
    // the input window runs forward. Their maximum is unchanged.
    PhaseBank::new(|i, p| 4. * impulse[4 * i + p])
}

/// Running 4x peak of one channel. Prepare on the control thread.
/// Block processing, queries and reset use only preallocated storage.
pub struct TruePeakChannel {
    phases: &'static PhaseBank<HALF>,
    extended: Vec<f64>,
    peak: f64,
}

impl TruePeakChannel {
    pub fn new(max_block: usize) -> Self {
        static PHASES: OnceLock<PhaseBank<HALF>> = OnceLock::new();
        Self {
            phases: PHASES.get_or_init(half_band),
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
            self.peak = self
                .phases
                .fold::<HISTORY>(&self.extended[1..end], self.peak);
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
        self.phases.fold::<HISTORY>(&tail[1..], self.peak)
    }

    pub fn flush(&mut self) {
        self.peak = self.flushed_true_peak();
        self.extended[..HISTORY].fill(0.);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/meter/true_peak.rs"]
mod tests;
