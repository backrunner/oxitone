//! Mixer metering (03-audio-runtime-spec.md §Meter): every MixerChannel
//! exposes peak/RMS from the fader output; the Master bus additionally
//! exposes a 4x oversampled true-peak estimate. The audio thread only
//! writes plain state; the display layer throttles reads and resets.

use oxitone_dsp::meter::Meter;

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

/// Master-only true-peak estimate: 4x upsampled peak. The two cascaded 2x
/// polyphase stages (upsampling only, no nonlinear stage between them) form
/// a pure LTI filter at 4x rate, so they are composed offline into a single
/// 4-branch polyphase bank over base-rate input — one pass, no intermediate
/// band buffers, vectorizer-friendly branches. The composite response is
/// the identical filter (conv of the zero-stuffed first-stage taps with the
/// second-stage taps, ×4 total stuffing gain); values differ from the
/// cascaded evaluation only by float rounding (~1e-6 relative).
pub struct TruePeakMeter {
    phases: [[f32; TP_PHASE_TAPS]; 4],
    hist_l: [f32; TP_HIST],
    hist_r: [f32; TP_HIST],
    /// Concat scratch: channel history followed by the current block.
    ext: Vec<f32>,
    peak: f32,
}

/// Composite 4x-rate impulse response length: first-stage taps zero-stuffed to
/// 4x (`2 * TAPS - 1`) convolved with the second-stage taps (`TAPS`).
const COMP_LEN: usize = 3 * crate::effects::oversample::TAPS - 2;
/// Base-rate history the composite 4x filter reaches back: `(COMP_LEN - 1) / 4`.
const TP_HIST: usize = (COMP_LEN - 1) / 4;
/// Branch length (phase 0 uses `TP_HIST + 1` taps; shorter branches are zero-padded).
const TP_PHASE_TAPS: usize = TP_HIST + 1;

/// Compose the two upsampling stages into 4 polyphase branches. Control
/// thread (O(TAPS²) convolution).
fn true_peak_phases() -> [[f32; TP_PHASE_TAPS]; 4] {
    let stage = crate::effects::oversample::lowpass_taps();
    let mut comp = [0.0f64; COMP_LEN];
    for (i, &a) in stage.iter().enumerate() {
        for (j, &b) in stage.iter().enumerate() {
            comp[2 * i + j] += a * b;
        }
    }
    let mut phases = [[0.0f32; TP_PHASE_TAPS]; 4];
    for (p, phase) in phases.iter_mut().enumerate() {
        for (t, tap) in phase.iter_mut().enumerate() {
            let k = p + 4 * t;
            if k < comp.len() {
                *tap = (4.0 * comp[k]) as f32;
            }
        }
    }
    phases
}

/// Upsample one channel 4x and fold the result into `peak`. RT-safe.
fn fold_channel(
    phases: &[[f32; TP_PHASE_TAPS]; 4],
    ext: &mut [f32],
    hist: &mut [f32; TP_HIST],
    input: &[f32],
    peak: &mut f32,
) {
    let frames = input.len();
    ext[..TP_HIST].copy_from_slice(hist);
    for (dst, &src) in ext[TP_HIST..TP_HIST + frames].iter_mut().zip(input) {
        *dst = if src.is_finite() { src } else { 0.0 };
    }
    let mut acc_peak = *peak;
    for n in 0..frames {
        let base = TP_HIST + n;
        // Fixed-size window (history + current sample) so the branch loops
        // fully unroll without bounds checks.
        let w: &[f32; TP_PHASE_TAPS] = ext[base + 1 - TP_PHASE_TAPS..=base]
            .try_into()
            .expect("window length is TP_PHASE_TAPS");
        for phase in phases {
            // Four independent partial sums over stride-4 taps keep the
            // accumulator chains short enough to overlap.
            let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for t in 0..TP_PHASE_TAPS / 4 {
                let b = 4 * t;
                s0 += phase[b] * w[TP_PHASE_TAPS - 1 - b];
                s1 += phase[b + 1] * w[TP_PHASE_TAPS - 2 - b];
                s2 += phase[b + 2] * w[TP_PHASE_TAPS - 3 - b];
                s3 += phase[b + 3] * w[TP_PHASE_TAPS - 4 - b];
            }
            s0 += phase[TP_PHASE_TAPS - 1] * w[0];
            let y = ((s0 + s2) + (s1 + s3)).abs();
            acc_peak = acc_peak.max(y);
        }
    }
    *peak = acc_peak;
    hist.copy_from_slice(&ext[frames..frames + TP_HIST]);
}

impl TruePeakMeter {
    pub fn new(max_block: usize) -> Self {
        Self {
            phases: true_peak_phases(),
            hist_l: [0.0; TP_HIST],
            hist_r: [0.0; TP_HIST],
            ext: vec![0.0; TP_HIST + max_block],
            peak: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.hist_l.fill(0.0);
        self.hist_r.fill(0.0);
        self.peak = 0.0;
    }

    /// Flush the polyphase FIR tail with zeros at end-of-stream so inter-sample
    /// peaks in the final `TP_HIST` frames are captured. RT-safe (no allocation).
    pub fn flush(&mut self) {
        let zeros = [0.0f32; TP_HIST];
        let mut ext = [0.0f32; 2 * TP_HIST];
        fold_channel(
            &self.phases,
            &mut ext,
            &mut self.hist_l,
            &zeros,
            &mut self.peak,
        );
        fold_channel(
            &self.phases,
            &mut ext,
            &mut self.hist_r,
            &zeros,
            &mut self.peak,
        );
    }

    /// Upsample one block 4x and track the inter-sample peak. RT-safe.
    pub fn add_block(&mut self, left: &[f32], right: &[f32]) {
        fold_channel(
            &self.phases,
            &mut self.ext,
            &mut self.hist_l,
            left,
            &mut self.peak,
        );
        fold_channel(
            &self.phases,
            &mut self.ext,
            &mut self.hist_r,
            right,
            &mut self.peak,
        );
    }

    /// Compute the true-peak including the flushed polyphase FIR tail without
    /// mutating `&self` (allocation-free stack scratch).
    pub fn flushed_true_peak(&self) -> f32 {
        let zeros = [0.0f32; TP_HIST];
        let mut ext = [0.0f32; 2 * TP_HIST];
        let mut hl = self.hist_l;
        let mut hr = self.hist_r;
        let mut peak = self.peak;
        fold_channel(&self.phases, &mut ext, &mut hl, &zeros, &mut peak);
        fold_channel(&self.phases, &mut ext, &mut hr, &zeros, &mut peak);
        peak
    }

    pub fn true_peak(&self) -> f32 {
        self.peak
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime/meter.rs"]
mod tests;
