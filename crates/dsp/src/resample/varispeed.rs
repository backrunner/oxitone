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
                let delta = self.target_rate - step;
                self.rate = if delta.abs() < 1e-10 {
                    self.target_rate
                } else {
                    step + delta * self.coefficient
                };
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
}
