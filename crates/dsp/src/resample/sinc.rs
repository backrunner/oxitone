//! Streaming windowed-sinc resampler over a mono `f32` stream.

mod fixed;
pub use fixed::{FixedRatePlan, FixedRateResampler};

use oxitone_core::wire::ResampleQuality;

use super::kernel::{dot_dual, kernel_spec, KernelSpec, SINC_PHASES};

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
    phase_error: f64,
    max_taps: usize,
    started: bool,
}

impl SincResampler {
    /// Allocate ring/scratch buffers for the default 256-tap kernel,
    /// `step <= max_step`, and pushes of at most `max_input_block` frames.
    pub fn new(max_step: f64, max_input_block: usize) -> Self {
        Self::with_quality(ResampleQuality::default(), max_step, max_input_block)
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
            phase_error: 0.0,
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
        self.phase_error = 0.0;
        self.started = false;
    }

    /// Prime the stream with `preroll` leading zeros in `O(preroll)` without
    /// running discarded startup convolutions. The next pushed sample lands at
    /// stream frame `preroll` (`read_pos = preroll`). RT-safe.
    pub fn prime_zeros(&mut self, preroll: u64) {
        let n = (preroll as usize).min(self.capacity);
        self.ring[..n].fill(0.0);
        self.ring[self.capacity..self.capacity + n].fill(0.0);
        self.written = n as u64;
        self.read_pos = n as f64;
        self.phase_error = 0.0;
        self.started = true;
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
    pub(super) fn push_frame(&mut self, x: f32) {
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
    pub(super) fn produce(&mut self, step: f64) -> f32 {
        if !self.started {
            self.read_pos = self.latency_input_frames(step);
            self.started = true;
        }
        let m = self.read_pos.floor() as u64;
        let frac = self.read_pos - m as f64;
        // Carry the rounding residual into the next step. At non-integer
        // ratios plain addition otherwise drifts as a long song progresses.
        let advance = step - self.phase_error;
        let next = self.read_pos + advance;
        self.phase_error = (next - self.read_pos) - advance;
        self.read_pos = next;

        if step == 1.0 && frac == 0.0 {
            return self.ring[(m & self.mask) as usize];
        }

        if step <= 1.0 {
            let taps = self.spec.taps;
            let half = (taps / 2) as u64;
            let pf = frac * SINC_PHASES as f64;
            let p = (pf as usize).min(SINC_PHASES - 1);
            let alpha = pf - p as f64;
            let (dot_a, dot_b) = if m + 1 >= half {
                let j0 = m + 1 - half;
                let start = (j0 & self.mask) as usize;
                let window = &self.ring[start..start + taps];
                let row_a = &self.spec.phase_taps[p * taps..(p + 1) * taps];
                let row_b = &self.spec.phase_taps[(p + 1) * taps..(p + 2) * taps];
                dot_dual(window, row_a, row_b)
            } else {
                let missing = (half - (m + 1)) as usize;
                let avail = taps - missing;
                let window = &self.ring[..avail];
                let row_a = &self.spec.phase_taps[p * taps + missing..(p + 1) * taps];
                let row_b = &self.spec.phase_taps[(p + 1) * taps + missing..(p + 2) * taps];
                dot_dual(window, row_a, row_b)
            };
            let acc = dot_a + (dot_b - dot_a) * alpha;
            let sum_a = self.spec.phase_sums[p];
            let sum = sum_a + (self.spec.phase_sums[p + 1] - sum_a) * alpha;
            return (acc / sum) as f32;
        }

        let d = step;
        let taps = self.taps_for(step);
        let half = (taps / 2) as u64;
        let table = self.spec.table;
        let max_idx = (table.len() - 2) as f64;
        let inv_d = 1.0 / d;
        let step_idx = SINC_PHASES as f64 * inv_d;
        let mut idx = ((1.0 - taps as f64 * 0.5 - frac) * inv_d + self.spec.taps as f64 * 0.5)
            * SINC_PHASES as f64;
        let mut sum = 0.0f64;
        let mut acc = 0.0f64;
        if m + 1 >= half {
            let j0 = m + 1 - half;
            let start = (j0 & self.mask) as usize;
            let window = &self.ring[start..start + taps];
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
        } else {
            let missing = (half - (m + 1)) as usize;
            let avail = taps - missing;
            let window = &self.ring[..avail];
            for k in 0..taps {
                if idx >= 0.0 && idx <= max_idx {
                    let i = idx as usize;
                    let f = idx - i as f64;
                    let a = table[i] as f64;
                    let w = a + (table[i + 1] as f64 - a) * f;
                    sum += w;
                    if k >= missing {
                        acc += w * window[k - missing] as f64;
                    }
                }
                idx += step_idx;
            }
        }
        if sum.abs() > 1e-18 {
            (acc / sum) as f32
        } else {
            0.0
        }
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
