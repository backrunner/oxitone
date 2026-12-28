//! Precompute exact rational phases on the control thread. This avoids
//! interpolating hundreds of coefficients per output on a device worker.
use std::sync::Arc;

use oxitone_core::wire::ResampleQuality;

use super::{even_ceil, kernel_spec, Processed, SincResampler, SINC_PHASES};
use crate::resample::bank::build_rows;

struct Phases {
    up: u64,
    down: u64,
    taps: usize,
    weights: Vec<f64>,
}

impl Phases {
    fn build(quality: ResampleQuality, input: f64, output: f64) -> Option<Self> {
        if input == output
            || [input, output]
                .iter()
                .any(|&r| r != f64::from(r as u32) || r < 1.)
        {
            return None;
        }
        let (mut gcd, mut rem) = (input as u64, output as u64);
        while rem != 0 {
            (gcd, rem) = (rem, gcd % rem);
        }
        let up = output as u64 / gcd;
        let down = input as u64 / gcd;
        if up > SINC_PHASES as u64 {
            return None;
        }
        let spec = kernel_spec(quality);
        let step = input / output;
        let taps = even_ceil(spec.taps as f64 * step.max(1.));
        // At most 2 MiB shared by every channel of this conversion.
        let weights = build_rows(spec, step, taps, up as usize, false, 1 << 18, |w| w)?;
        Some(Self {
            up,
            down,
            taps,
            weights,
        })
    }
}

/// Control-thread configuration shared by all channels at a fixed rate.
pub struct FixedRatePlan {
    quality: ResampleQuality,
    step: f64,
    phases: Option<Arc<Phases>>,
}

impl FixedRatePlan {
    /// Rates must be positive and finite. Fractional rates and ratios too
    /// large for the bank use the full streaming kernel without rounding.
    pub fn new(quality: ResampleQuality, input: f64, output: f64) -> Self {
        Self {
            quality,
            step: input / output,
            phases: Phases::build(quality, input, output).map(Arc::new),
        }
    }

    /// Allocate an independent pre-rolled channel. Its first output
    /// corresponds to input frame zero, including for very short clips.
    pub fn channel(&self, max_input_block: usize) -> FixedRateResampler {
        let mut stream = SincResampler::with_quality(self.quality, self.step, max_input_block);
        stream.prime_zeros(stream.latency_input_frames(self.step) as u64);
        FixedRateResampler {
            stream,
            step: self.step,
            phases: self.phases.clone(),
            window: 0,
            phase: 0,
        }
    }
}

/// Fixed-rate mono stream. Both paths use the same mirrored input ring.
pub struct FixedRateResampler {
    stream: SincResampler,
    step: f64,
    phases: Option<Arc<Phases>>,
    window: u64,
    phase: u64,
}

impl FixedRateResampler {
    /// Input samples required beyond the sample being reconstructed.
    pub fn lookahead(&self) -> usize {
        self.stream.taps_for(self.step) / 2
    }

    /// Push as many input frames as possible and report progress. RT-safe.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) -> Processed {
        let Some(bank) = &self.phases else {
            return self.stream.process(input, output, self.step);
        };
        let mut consumed = 0;
        let mut produced = 0;
        while produced < output.len() {
            while self.stream.written < self.window + bank.taps as u64 {
                if consumed == input.len() {
                    return Processed { consumed, produced };
                }
                self.stream.push_frame(input[consumed]);
                consumed += 1;
            }
            let start = (self.window & self.stream.mask) as usize;
            let samples = &self.stream.ring[start..start + bank.taps];
            let row = self.phase as usize * bank.taps;
            output[produced] = dot(samples, &bank.weights[row..row + bank.taps]);
            produced += 1;
            self.phase += bank.down;
            self.window += self.phase / bank.up;
            self.phase %= bank.up;
        }
        Processed { consumed, produced }
    }
}

#[inline]
fn dot(samples: &[f32], weights: &[f64]) -> f32 {
    let mut sums = [0_f64; 4];
    let (x, xt) = samples.as_chunks::<4>();
    let (w, wt) = weights.as_chunks::<4>();
    // Keep the four f64 lanes explicit. A per-tap range iterator can consume
    // the device worker's deadline in unoptimized builds.
    for (sample, weight) in x.iter().zip(w) {
        sums[0] += sample[0] as f64 * weight[0];
        sums[1] += sample[1] as f64 * weight[1];
        sums[2] += sample[2] as f64 * weight[2];
        sums[3] += sample[3] as f64 * weight[3];
    }
    for (sample, weight) in xt.iter().zip(wt) {
        sums[0] += f64::from(*sample) * weight;
    }
    ((sums[0] + sums[1]) + (sums[2] + sums[3])) as f32
}

#[cfg(test)]
#[path = "../../../tests/unit/resample/fixed.rs"]
mod tests;
