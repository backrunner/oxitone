//! Export metering: sample peak, 4x oversampled true peak, and EBU R128
//! integrated loudness (06-format-and-export.md §Render report). Computed
//! streaming on the same rendered blocks that go to the WAV files — never a
//! second render pass.
//!
//! K-weighting and gates are shared with the preview loudness meter.
//! Gating: 400 ms blocks with 75 % overlap, absolute gate −70 LUFS,
//! relative gate −10 LU, stereo channels weighted 1.0.

use oxitone_dsp::meter::{integrated_lufs, LoudnessAccumulator, LoudnessHop};
use oxitone_mixer::TruePeakMeter;

/// Per-file accumulating loudness/peak meter. `add_block` is RT-safe except
/// for the 100 ms hop push (control-rate bookkeeping on the render thread,
/// bounded by the render length).
pub struct FileMeter {
    weighting: LoudnessAccumulator,
    hops: Vec<LoudnessHop>,
    peak: f32,
    true_peak: TruePeakMeter,
    frames: u64,
}

impl FileMeter {
    pub fn new(sample_rate: u32, max_block: usize) -> Self {
        Self {
            weighting: LoudnessAccumulator::new(sample_rate),
            hops: Vec::new(),
            peak: 0.0,
            true_peak: TruePeakMeter::new(max_block),
            frames: 0,
        }
    }

    pub fn add_block(&mut self, left: &[f32], right: &[f32]) {
        debug_assert_eq!(left.len(), right.len());
        let mut peak = self.peak;
        for (&xl, &xr) in left.iter().zip(right) {
            peak = peak.max(xl.abs()).max(xr.abs());
            if let Some(hop) = self.weighting.add_frame(xl, xr) {
                self.hops.push(hop);
            }
        }
        self.peak = peak;
        self.true_peak.add_block(left, right);
        self.frames += left.len() as u64;
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// `(peak_dbfs, true_peak_dbfs, integrated_lufs)`. Empty/silent renders
    /// report `-inf` loudness and peaks. Includes the flushed polyphase FIR
    /// true-peak tail so end-of-file transients are never missed.
    pub fn finish(&self) -> (f64, f64, f64) {
        let tp = if self.frames > 0 {
            self.true_peak.flushed_true_peak()
        } else {
            0.0
        };
        let to_db = |v: f64| {
            if v > 0.0 {
                20.0 * v.log10()
            } else {
                f64::NEG_INFINITY
            }
        };
        (
            to_db(f64::from(self.peak)),
            to_db(tp),
            integrated_lufs(&self.hops),
        )
    }
}

#[cfg(test)]
#[path = "../tests/unit/loudness.rs"]
mod tests;
