//! PCM level, loudness, and offline delivery meters. Each caller owns its history.

mod delivery;
mod loudness;
mod phase_bank;
mod true_peak;

pub use delivery::DeliveryPeakMeter;
pub use loudness::{integrated_lufs, window_lufs, LoudnessAccumulator, LoudnessHop};
pub use true_peak::TruePeakChannel;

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
        let (chunks, rem) = buf.as_chunks::<4>();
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
