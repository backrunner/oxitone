//! Smoothed varispeed reader built on `SincResampler`.

use oxitone_core::wire::ResampleQuality;

use super::sinc::{Processed, SincResampler};

/// Varispeed playback path for `rate`/`repitch`: identical kernel to
/// `SincResampler`, with the rate updated at block boundaries and smoothed
/// per sample; the playback position is the resampler's `f64` read position
/// integrated once per output sample (03-audio-runtime-spec.md §Sample
/// player). RT-safe after `new`.
pub struct VarispeedReader {
    core: SincResampler,
    rate: f64,
    target_rate: f64,
    coefficient: f64,
    max_rate: f64,
}

impl VarispeedReader {
    /// `max_rate` bounds the rate parameter (spec range 0.25..4).
    pub fn new(max_rate: f64, max_input_block: usize, sample_rate: f64, smoothing_ms: f64) -> Self {
        Self::with_quality(
            ResampleQuality::default(),
            max_rate,
            max_input_block,
            sample_rate,
            smoothing_ms,
        )
    }

    pub fn with_quality(
        quality: ResampleQuality,
        max_rate: f64,
        max_input_block: usize,
        sample_rate: f64,
        smoothing_ms: f64,
    ) -> Self {
        let time_constant = smoothing_ms.max(0.01) / 1000.;
        Self {
            core: SincResampler::with_quality(quality, max_rate.max(1.0), max_input_block),
            rate: 1.,
            target_rate: 1.,
            coefficient: -(-1. / (time_constant * sample_rate)).exp_m1(),
            max_rate: max_rate.max(1.0),
        }
    }

    /// Base kernel tap count at unity/upsampling ratios.
    pub fn base_taps(&self) -> usize {
        self.core.base_taps()
    }

    /// Block-boundary (control-rate) rate update.
    pub fn set_rate(&mut self, rate: f64) {
        self.target_rate = rate.clamp(1e-3, self.max_rate);
    }

    /// Initialize a pre-rolled stream at its known starting rate without a ramp.
    /// Caller must provide enough history for the target kernel before producing.
    pub fn snap_rate(&mut self, rate: f64) {
        self.set_rate(rate);
        self.rate = self.target_rate;
    }

    pub fn reset(&mut self) {
        self.core.reset();
        self.snap_rate(1.0);
    }

    /// Prime with `preroll` leading zeros and snap directly to `initial_rate`
    /// without running discarded startup convolutions. RT-safe.
    pub fn prime_zeros(&mut self, preroll: u64, initial_rate: f64) {
        self.core.prime_zeros(preroll);
        self.snap_rate(initial_rate);
    }

    /// Playback position in input frames (f64, per-sample integrated).
    pub fn position(&self) -> f64 {
        self.core.input_position()
    }

    /// Push `input` and produce up to `output.len()` frames at the smoothed
    /// rate. RT-safe.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) -> Processed {
        let mut consumed = 0;
        let mut produced = 0;
        loop {
            while produced < output.len() {
                let step = self.rate;
                if !self.core.can_produce(step) {
                    break;
                }
                output[produced] = self.core.produce(step);
                self.smooth_rate();
                produced += 1;
            }
            if produced == output.len() || consumed == input.len() {
                break;
            }
            self.core.push_frame(input[consumed]);
            consumed += 1;
        }
        Processed { consumed, produced }
    }

    #[inline]
    fn smooth_rate(&mut self) {
        let delta = self.target_rate - self.rate;
        self.rate = if delta.abs() < 1e-10 {
            self.target_rate
        } else {
            self.rate + delta * self.coefficient
        };
    }

    /// Equivalent to two independent calls to `process`. Aligned readers share
    /// the same filter weights. Independent clocks or differently sized
    /// packets still advance each channel by its own consumed/produced count.
    pub fn process_stereo(
        [left, right]: &mut [Self; 2],
        [in_l, in_r]: [&[f32]; 2],
        [out_l, out_r]: [&mut [f32]; 2],
    ) -> [Processed; 2] {
        if in_l.len() != in_r.len()
            || out_l.len() != out_r.len()
            || left.rate != right.rate
            || left.target_rate != right.target_rate
            || left.coefficient != right.coefficient
            || !left.core.is_aligned(&right.core)
        {
            return [left.process(in_l, out_l), right.process(in_r, out_r)];
        }
        let mut consumed = 0;
        let mut produced = 0;
        loop {
            while produced < out_l.len() && left.core.can_produce(left.rate) {
                let [l, r] = left.core.produce_pair(&mut right.core, left.rate);
                out_l[produced] = l;
                out_r[produced] = r;
                left.smooth_rate();
                produced += 1;
            }
            if produced == out_l.len() || consumed == in_l.len() {
                break;
            }
            left.core.push_frame(in_l[consumed]);
            right.core.push_frame(in_r[consumed]);
            consumed += 1;
        }
        right.rate = left.rate;
        [Processed { consumed, produced }; 2]
    }
}
