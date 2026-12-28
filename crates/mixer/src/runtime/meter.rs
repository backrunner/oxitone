//! Mixer metering (03-audio-runtime-spec.md §Meter): every MixerChannel
//! exposes peak/RMS from the fader output; the Master bus additionally
//! exposes a 4x oversampled true-peak estimate. The audio thread only
//! writes plain state; the display layer throttles reads and resets.

use oxitone_dsp::meter::{Meter, TruePeakChannel};

/// Stereo peak/RMS accumulator for one mixer channel.
pub struct BusMeter {
    left: Meter,
    right: Meter,
}

impl BusMeter {
    pub fn new() -> Self {
        Self {
            left: Meter::new(),
            right: Meter::new(),
        }
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    /// Fold one fader-output block into the accumulators. RT-safe.
    pub fn add_block(&mut self, left: &[f32], right: &[f32]) {
        self.left.add_block(left);
        self.right.add_block(right);
    }

    /// Peak across both channels.
    pub fn peak(&self) -> f32 {
        self.left.peak().max(self.right.peak())
    }

    /// RMS averaged across both channels.
    pub fn rms(&self) -> f32 {
        let frames = self.left.frames() + self.right.frames();
        if frames == 0 {
            return 0.0;
        }
        let sum_sq = self.left.rms() as f64 * self.left.rms() as f64 * self.left.frames() as f64
            + self.right.rms() as f64 * self.right.rms() as f64 * self.right.frames() as f64;
        (sum_sq / frames as f64).sqrt() as f32
    }
}

impl Default for BusMeter {
    fn default() -> Self {
        Self::new()
    }
}

/// Master 4x peak over independent left and right reconstruction histories.
pub struct TruePeakMeter {
    left: TruePeakChannel,
    right: TruePeakChannel,
}

impl TruePeakMeter {
    pub fn new(max_block: usize) -> Self {
        Self {
            left: TruePeakChannel::new(max_block),
            right: TruePeakChannel::new(max_block),
        }
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn add_block(&mut self, left: &[f32], right: &[f32]) {
        self.left.add_block(left);
        self.right.add_block(right);
    }

    pub fn true_peak(&self) -> f64 {
        self.left.true_peak().max(self.right.true_peak())
    }

    /// Finalize both channels and clear the filter histories.
    pub fn flush(&mut self) {
        self.left.flush();
        self.right.flush();
    }

    /// Include both FIR tails without changing the running meter.
    pub fn flushed_true_peak(&self) -> f64 {
        self.left
            .flushed_true_peak()
            .max(self.right.flushed_true_peak())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime/meter.rs"]
mod tests;
