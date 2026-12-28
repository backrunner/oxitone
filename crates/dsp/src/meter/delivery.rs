//! Offline delivery uses the higher of two 4× reconstructions.
//! The cascaded half-band path matches the mixer. The full-band 48-tap
//! Kaiser path matches the independent check:delivery filter.

use super::{phase_bank::PhaseBank, TruePeakChannel};
use crate::resample::{kaiser, sinc};

const BLOCK: usize = 256;
const TAPS: usize = 48;
const HISTORY: usize = TAPS - 1;

fn tap(i: usize, phase: usize) -> f64 {
    let offset = i as f64 + 1. - (TAPS / 2) as f64 - phase as f64 / 4.;
    sinc(offset) * kaiser(offset / (TAPS / 2) as f64, 12.)
}

/// Peak amplitude for finite mono PCM. Prepare on a control thread and call
/// `finish_channel` once per channel, including the last one.
pub struct DeliveryPeakMeter {
    half_band: TruePeakChannel,
    phases: PhaseBank<{ TAPS / 2 }>,
    extended: [f64; HISTORY + BLOCK],
    peak: f64,
}

impl DeliveryPeakMeter {
    pub fn new() -> Self {
        Self {
            half_band: TruePeakChannel::new(BLOCK),
            phases: PhaseBank::new(tap),
            extended: [0.; HISTORY + BLOCK],
            peak: 0.,
        }
    }

    pub fn add_block(&mut self, channel: &[f32]) {
        self.half_band.add_block(channel);
        self.add_kaiser(channel);
    }

    fn add_kaiser(&mut self, channel: &[f32]) {
        for samples in channel.chunks(BLOCK) {
            let end = HISTORY + samples.len();
            for (x, &s) in self.extended[HISTORY..end].iter_mut().zip(samples) {
                *x = f64::from(s);
            }
            self.peak = self.phases.fold::<TAPS>(&self.extended[..end], self.peak);
            self.extended.copy_within(samples.len()..end, 0);
        }
    }

    /// Include both FIR tails, then clear history for the next channel.
    pub fn finish_channel(&mut self) -> f64 {
        self.add_kaiser(&[0.; HISTORY]);
        let half_band = self.half_band.flushed_true_peak();
        self.half_band.reset();
        self.extended[..HISTORY].fill(0.);
        half_band.max(std::mem::take(&mut self.peak))
    }
}

impl Default for DeliveryPeakMeter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/meter/delivery.rs"]
mod tests;
