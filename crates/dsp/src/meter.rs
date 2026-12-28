//! Peak/RMS metering helpers for mixer channels. All functions are RT-safe;
//! meters only write plain state, atomics/rings live in the mixer crate.

mod delivery;

pub use delivery::DeliveryPeakMeter;

use crate::biquad::{BiquadCoeffs, BiquadF64};

/// One channel of ITU-R BS.1770-5 K-weighting (Annex 1, Tables 1–2).
/// Derive both poles at the working rate. The first stage specifies
/// separate high and band gains, the RLB numerator remains [1, -2, 1].
pub fn k_weighting(sample_rate: u32) -> [BiquadF64; 2] {
    const RLB_HZ: f64 = 38.13547087602444;
    const RLB_Q: f64 = 0.5003270373238773;
    let rate = f64::from(sample_rate.max(8000));
    let g48 = (std::f64::consts::PI * RLB_HZ / 48_000.0).tan();
    let rlb_ref_gain = 1. + g48 / RLB_Q + g48 * g48;
    let section = |hz: f64, q: f64, gains: Option<(f64, f64)>| {
        let g = (std::f64::consts::PI * hz / rate).tan();
        let k = g / q;
        let g2 = g * g;
        let scale = (1. + k + g2).recip();
        let [b0, b1, b2] = match gains {
            Some((high, band)) => [
                (high + g2 + band * k) * scale,
                2. * (g2 - high) * scale,
                (high + g2 - band * k) * scale,
            ],
            None => {
                let g_rlb = if sample_rate == 48_000 {
                    1.0
                } else {
                    rlb_ref_gain * scale
                };
                [g_rlb, -2. * g_rlb, g_rlb]
            }
        };
        BiquadF64::new(BiquadCoeffs {
            b0,
            b1,
            b2,
            a1: 2. * (g2 - 1.) * scale,
            a2: (1. - k + g2) * scale,
        })
    };
    let high = 10f64.powf(3.999843853973347 / 20.);
    let band = high.powf(0.4996667741545416);
    [
        section(1681.974450955533, 0.7071752369554196, Some((high, band))),
        section(RLB_HZ, RLB_Q, None),
    ]
}

/// Stereo integrated LUFS from sums of K-weighted squares in complete
/// 100 ms hops. Evaluate both gates in linear energy so the viewer can
/// reuse this routine on its retained history without scratch allocation.
pub fn integrated_lufs(hops: &[f64], hop_frames: usize) -> f64 {
    if hops.len() < 4 || hop_frames == 0 {
        return f64::NEG_INFINITY;
    }
    let frames = 4. * hop_frames as f64;
    let absolute = 10f64.powf((-70. + 0.691) / 10.);
    let mean_above = |threshold: f64| {
        let mut sum = 0.;
        let mut count = 0usize;
        for window in hops.windows(4) {
            let energy = window.iter().sum::<f64>() / frames;
            if energy > threshold {
                sum += energy;
                count += 1;
            }
        }
        sum / count.max(1) as f64
    };
    let relative = mean_above(absolute) * 0.1;
    -0.691 + 10. * mean_above(absolute.max(relative)).log10()
}

/// Absolute peak of a block (non-finite samples ignored as 0.0). RT-safe.
pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |acc, &x| {
        acc.max(if x.is_finite() { x.abs() } else { 0.0 })
    })
}

/// RMS of a block, computed with an `f64` accumulator. RT-safe.
pub fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum: f64 = buf
        .iter()
        .map(|&x| {
            let d = if x.is_finite() { x as f64 } else { 0.0 };
            d * d
        })
        .sum();
    (sum / buf.len() as f64).sqrt() as f32
}

/// Accumulating meter over multiple blocks; read and `reset` from the
/// control side at display rate.
pub struct Meter {
    peak: f32,
    sum_sq: f64,
    frames: u64,
}

impl Meter {
    pub fn new() -> Self {
        Self {
            peak: 0.0,
            sum_sq: 0.0,
            frames: 0,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Fold one block into the accumulator. RT-safe.
    pub fn add_block(&mut self, buf: &[f32]) {
        let mut p0 = self.peak;
        let mut p1 = 0.0f32;
        let mut p2 = 0.0f32;
        let mut p3 = 0.0f32;
        let (mut s0, mut s1, mut s2, mut s3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let chunks = buf.chunks_exact(4);
        let rem = chunks.remainder();
        for c in chunks {
            let a0 = if c[0].is_finite() { c[0] } else { 0.0 };
            let a1 = if c[1].is_finite() { c[1] } else { 0.0 };
            let a2 = if c[2].is_finite() { c[2] } else { 0.0 };
            let a3 = if c[3].is_finite() { c[3] } else { 0.0 };
            p0 = p0.max(a0.abs());
            p1 = p1.max(a1.abs());
            p2 = p2.max(a2.abs());
            p3 = p3.max(a3.abs());
            let (d0, d1, d2, d3) = (a0 as f64, a1 as f64, a2 as f64, a3 as f64);
            s0 += d0 * d0;
            s1 += d1 * d1;
            s2 += d2 * d2;
            s3 += d3 * d3;
        }
        let mut peak = p0.max(p1).max(p2.max(p3));
        let mut sum_sq = (s0 + s1) + (s2 + s3);
        for &raw in rem {
            let x = if raw.is_finite() { raw } else { 0.0 };
            peak = peak.max(x.abs());
            let d = x as f64;
            sum_sq += d * d;
        }
        self.peak = peak;
        self.sum_sq += sum_sq;
        self.frames += buf.len() as u64;
    }

    pub fn peak(&self) -> f32 {
        self.peak
    }

    pub fn rms(&self) -> f32 {
        if self.frames == 0 {
            0.0
        } else {
            (self.sum_sq / self.frames as f64).sqrt() as f32
        }
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }
}

impl Default for Meter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../tests/unit/meter.rs"]
mod tests;
