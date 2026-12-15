//! Export metering: sample peak, 4x oversampled true peak, and EBU R128
//! integrated loudness (06-format-and-export.md §Render report). Computed
//! streaming on the same rendered blocks that go to the WAV files — never a
//! second render pass.
//!
//! K-weighting and gates are shared with the preview loudness meter.
//! Gating: 400 ms blocks with 75 % overlap, absolute gate −70 LUFS,
//! relative gate −10 LU, stereo channels weighted 1.0.

use oxitone_dsp::{
    biquad::BiquadF64,
    meter::{integrated_lufs, k_weighting},
};
use oxitone_mixer::TruePeakMeter;

/// Per-file accumulating loudness/peak meter. `add_block` is RT-safe except
/// for the 100 ms hop push (control-rate bookkeeping on the render thread,
/// bounded by the render length).
pub struct FileMeter {
    k: [[BiquadF64; 2]; 2],
    hop: usize,
    hop_pos: usize,
    acc: [f64; 2],
    hops: Vec<f64>,
    peak: f32,
    true_peak: TruePeakMeter,
    frames: u64,
}

impl FileMeter {
    pub fn new(sample_rate: u32, max_block: usize) -> Self {
        Self {
            k: std::array::from_fn(|_| k_weighting(sample_rate)),
            hop: ((sample_rate as usize) / 10).max(1),
            hop_pos: 0,
            acc: [0.0; 2],
            hops: Vec::new(),
            peak: 0.0,
            true_peak: TruePeakMeter::new(max_block),
            frames: 0,
        }
    }

    pub fn add_block(&mut self, left: &[f32], right: &[f32]) {
        debug_assert_eq!(left.len(), right.len());
        // One pass over both channels: the two K-weighting chains are
        // independent recurrences, so interleaving them in a single loop
        // overlaps their latencies. Per-channel operation order (and the
        // hop-boundary bookkeeping) is unchanged from channel-major
        // processing, so results are identical.
        let [k_l, k_r] = &mut self.k;
        let mut acc_l = self.acc[0];
        let mut acc_r = self.acc[1];
        let mut peak = self.peak;
        for (&xl, &xr) in left.iter().zip(right.iter()) {
            peak = peak.max(xl.abs()).max(xr.abs());
            let sl = k_l[0].next(xl);
            let yl = k_l[1].next(sl);
            let sr = k_r[0].next(xr);
            let yr = k_r[1].next(sr);
            acc_l += f64::from(yl) * f64::from(yl);
            acc_r += f64::from(yr) * f64::from(yr);
            self.hop_pos += 1;
            if self.hop_pos == self.hop {
                self.hop_pos = 0;
                self.hops.push(acc_l + acc_r);
                acc_l = 0.0;
                acc_r = 0.0;
            }
        }
        self.acc = [acc_l, acc_r];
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
        let to_db = |v: f32| {
            if v > 0.0 {
                20.0 * (v as f64).log10()
            } else {
                f64::NEG_INFINITY
            }
        };
        (
            to_db(self.peak),
            to_db(tp),
            integrated_lufs(&self.hops, self.hop),
        )
    }
}

#[cfg(test)]
#[path = "../tests/unit/loudness.rs"]
mod tests;
