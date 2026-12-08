//! Streaming windowed-sinc resampler and smoothed varispeed reader.

use oxitone_core::wire::ResampleQuality;

use crate::gain_pan::OnePoleSmoother;

use super::kernel::{dot_dual_f32, kernel_spec, KernelSpec, SINC_PHASES};

/// Frames consumed/produced by a streaming call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Processed {
    pub consumed: usize,
    pub produced: usize,
}

fn even_ceil(x: f64) -> usize {
    let t = x.ceil() as usize;
    (t + 1) & !1
}

/// Streaming windowed-sinc resampler over a mono `f32` stream.
pub struct SincResampler {
    spec: KernelSpec,
    /// Mirrored ring buffer (`2 * capacity`) so every `[j0..j0+taps]` window is
    /// a single contiguous slice with zero wraparound branches.
    ring: Vec<f32>,
    capacity: usize,
    mask: u64,
    written: u64,
    read_pos: f64,
    max_taps: usize,
    started: bool,
}

impl SincResampler {
    /// Allocate ring/scratch buffers for the default 64-tap kernel,
    /// `step <= max_step`, and pushes of at most `max_input_block` frames.
    pub fn new(max_step: f64, max_input_block: usize) -> Self {
        Self::with_quality(ResampleQuality::Sinc64, max_step, max_input_block)
    }

    /// Allocate ring/scratch buffers for the selected quality tier. Control thread only.
    pub fn with_quality(quality: ResampleQuality, max_step: f64, max_input_block: usize) -> Self {
        let spec = kernel_spec(quality);
        let max_taps = even_ceil(spec.taps as f64 * max_step.max(1.0));
        let capacity = (max_taps + 2 * max_input_block + 8).next_power_of_two();
        Self {
            spec,
            ring: vec![0.0; capacity * 2],
            capacity,
            mask: capacity as u64 - 1,
            written: 0,
            read_pos: 0.0,
            max_taps,
            started: false,
        }
    }

    /// Base kernel tap count at unity/upsampling ratios.
    pub fn base_taps(&self) -> usize {
        self.spec.taps
    }

    /// Back to the initial state; keeps allocations. Control thread only.
    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.written = 0;
        self.read_pos = 0.0;
        self.started = false;
    }

    /// Effective tap count for a step; `d = max(step, 1)` stretches the
    /// kernel so the anti-alias cutoff scales with the downsample factor.
    #[inline]
    fn taps_for(&self, step: f64) -> usize {
        if step <= 1.0 {
            self.spec.taps
        } else {
            even_ceil(self.spec.taps as f64 * step).min(self.max_taps)
        }
    }

    /// Group delay in input frames for a given step. The first produced
    /// frame corresponds to input position `latency(step)`.
    pub fn latency_input_frames(&self, step: f64) -> f64 {
        (self.taps_for(step) / 2 - 1) as f64
    }

    /// Absolute input position of the next output frame.
    pub fn input_position(&self) -> f64 {
        self.read_pos
    }

    /// Push one input frame into both halves of the mirrored ring. RT-safe.
    #[inline]
    fn push_frame(&mut self, x: f32) {
        let idx = (self.written & self.mask) as usize;
        self.ring[idx] = x;
        self.ring[idx + self.capacity] = x;
        self.written += 1;
    }

    /// Whether a full kernel window of input is available. RT-safe.
    #[inline]
    pub fn can_produce(&self, step: f64) -> bool {
        if !self.started {
            return self.written >= self.taps_for(step) as u64;
        }
        let m = self.read_pos.floor() as u64;
        m + (self.taps_for(step) / 2) as u64 <= self.written.saturating_sub(1)
    }

    /// Produce one output frame; `can_produce(step)` must hold. RT-safe.
    #[inline]
    fn produce(&mut self, step: f64) -> f32 {
        if !self.started {
            self.read_pos = self.latency_input_frames(step);
            self.started = true;
        }
        let m = self.read_pos.floor() as u64;
        let frac = self.read_pos - m as f64;
        self.read_pos += step;

        if step == 1.0 && frac == 0.0 {
            return self.ring[(m & self.mask) as usize];
        }

        if step <= 1.0 {
            let taps = self.spec.taps;
            let j0 = m + 1 - (taps / 2) as u64;
            let start = (j0 & self.mask) as usize;
            let window = &self.ring[start..start + taps];
            let pf = frac * SINC_PHASES as f64;
            let p = (pf as usize).min(SINC_PHASES - 1);
            let alpha = pf - p as f64;
            let row_a = &self.spec.phase_taps[p * taps..(p + 1) * taps];
            let row_b = &self.spec.phase_taps[(p + 1) * taps..(p + 2) * taps];
            let (dot_a, dot_b) = dot_dual_f32(window, row_a, row_b);
            let acc = dot_a + (dot_b - dot_a) * alpha;
            let sum_a = self.spec.phase_sums[p];
            let sum = sum_a + (self.spec.phase_sums[p + 1] - sum_a) * alpha;
            return (acc / sum) as f32;
        }

        let d = step;
        let taps = self.taps_for(step);
        let j0 = m + 1 - (taps / 2) as u64;
        let start = (j0 & self.mask) as usize;
        let window = &self.ring[start..start + taps];
        let table = self.spec.table;
        let max_idx = (table.len() - 2) as f64;
        let inv_d = 1.0 / d;
        let step_idx = SINC_PHASES as f64 * inv_d;
        let mut idx = ((1.0 - taps as f64 * 0.5 - frac) * inv_d + self.spec.taps as f64 * 0.5)
            * SINC_PHASES as f64;
        let mut sum = 0.0f64;
        let mut acc = 0.0f64;
        for &sample in window {
            if idx >= 0.0 && idx <= max_idx {
                let i = idx as usize;
                let f = idx - i as f64;
                let a = table[i] as f64;
                let w = a + (table[i + 1] as f64 - a) * f;
                sum += w;
                acc += w * sample as f64;
            }
            idx += step_idx;
        }
        (acc / sum) as f32
    }

    /// Push `input`, then produce while input window and output space last.
    /// `step` is input frames per output frame (`in_rate / out_rate`).
    /// RT-safe.
    pub fn process(&mut self, input: &[f32], output: &mut [f32], step: f64) -> Processed {
        debug_assert!(step > 0.0 && self.taps_for(step) <= self.max_taps);
        let mut consumed = 0;
        let mut produced = 0;
        loop {
            while produced < output.len() && self.can_produce(step) {
                output[produced] = self.produce(step);
                produced += 1;
            }
            if produced == output.len() || consumed == input.len() {
                break;
            }
            self.push_frame(input[consumed]);
            consumed += 1;
        }
        Processed { consumed, produced }
    }
}

/// Varispeed playback path for `rate`/`repitch`: identical kernel to
/// `SincResampler`, with the rate updated at block boundaries and smoothed
/// per sample; the playback position is the resampler's `f64` read position
/// integrated once per output sample (03-audio-runtime-spec.md §Sample
/// player). RT-safe after `new`.
pub struct VarispeedReader {
    core: SincResampler,
    rate: OnePoleSmoother,
    max_rate: f64,
}

impl VarispeedReader {
    /// `max_rate` bounds the rate parameter (spec range 0.25..4).
    pub fn new(max_rate: f64, max_input_block: usize, sample_rate: f64, smoothing_ms: f64) -> Self {
        Self::with_quality(
            ResampleQuality::Sinc64,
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
        let mut rate = OnePoleSmoother::new(sample_rate, smoothing_ms);
        rate.snap(1.0);
        Self {
            core: SincResampler::with_quality(quality, max_rate.max(1.0), max_input_block),
            rate,
            max_rate: max_rate.max(1.0),
        }
    }

    /// Base kernel tap count at unity/upsampling ratios.
    pub fn base_taps(&self) -> usize {
        self.core.base_taps()
    }

    /// Block-boundary (control-rate) rate update.
    pub fn set_rate(&mut self, rate: f64) {
        self.rate.set_target(rate.clamp(1e-3, self.max_rate) as f32);
    }

    /// Initialize a pre-rolled stream at its known starting rate without a ramp.
    /// Caller must provide enough history for the target kernel before producing.
    pub fn snap_rate(&mut self, rate: f64) {
        self.rate.snap(rate.clamp(1e-3, self.max_rate) as f32);
    }

    pub fn reset(&mut self) {
        self.core.reset();
        self.rate.snap(1.0);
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
                let step = self.rate.value() as f64;
                if !self.core.can_produce(step) {
                    break;
                }
                output[produced] = self.core.produce(step);
                self.rate.next_sample();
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
