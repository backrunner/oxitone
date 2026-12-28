//! Offline delivery uses the higher of two 4× reconstructions.
//! The cascaded half-band path matches the mixer. The full-band 48-tap
//! Kaiser path matches the independent check:delivery filter.

use crate::oversample::{Oversampler4x, LATENCY_4X};
use crate::resample::{kaiser, sinc};

const BLOCK: usize = 256;
const TAPS: usize = 48;
const HISTORY: usize = TAPS - 1;
const TAIL: usize = if LATENCY_4X > HISTORY {
    LATENCY_4X
} else {
    HISTORY
};

/// Peak amplitude for finite mono PCM. Prepare on a control thread and call
/// `finish_channel` once per channel, including the last one.
pub struct DeliveryPeakMeter {
    half_band: Oversampler4x,
    phases: [[f64; TAPS]; 3],
    extended: [f64; HISTORY + BLOCK],
    peak: f64,
}

impl DeliveryPeakMeter {
    pub fn new() -> Self {
        // Phase zero is the original sample. The delivery filter has unit
        // gain at its centre, with no independent gain change per phase.
        let phases = std::array::from_fn(|p| {
            std::array::from_fn(|k| {
                let offset = k as f64 + 1. - (TAPS / 2) as f64 - (p + 1) as f64 / 4.;
                sinc(offset) * kaiser(offset / (TAPS / 2) as f64, 12.)
            })
        });
        Self {
            half_band: Oversampler4x::new(BLOCK),
            phases,
            extended: [0.; HISTORY + BLOCK],
            peak: 0.,
        }
    }

    pub fn add_block(&mut self, channel: &[f32]) {
        for samples in channel.chunks(BLOCK) {
            for &v in self.half_band.upsample(samples).iter() {
                self.peak = self.peak.max(f64::from(v).abs());
            }
            let end = HISTORY + samples.len();
            for (x, &s) in self.extended[HISTORY..end].iter_mut().zip(samples) {
                *x = f64::from(s);
            }
            for window in self.extended[..end].windows(TAPS) {
                let w: &[f64; TAPS] = window.try_into().expect("48-tap window");
                for phase in &self.phases {
                    self.peak = self.peak.max(dot(w, phase).abs());
                }
            }
            self.extended.copy_within(samples.len()..end, 0);
        }
    }

    /// Include both FIR tails, then clear history for the next channel.
    pub fn finish_channel(&mut self) -> f64 {
        self.add_block(&[0.; TAIL]);
        self.half_band.reset();
        self.extended[..HISTORY].fill(0.);
        std::mem::take(&mut self.peak)
    }
}

impl Default for DeliveryPeakMeter {
    fn default() -> Self {
        Self::new()
    }
}

fn dot(window: &[f64; TAPS], taps: &[f64; TAPS]) -> f64 {
    let mut partials = [0.; 4];
    for i in 0..TAPS / 4 {
        for (lane, sum) in partials.iter_mut().enumerate() {
            let k = i * 4 + lane;
            *sum += window[k] * taps[k];
        }
    }
    (partials[0] + partials[1]) + (partials[2] + partials[3])
}

#[cfg(test)]
#[path = "../../tests/unit/meter/delivery.rs"]
mod tests;
