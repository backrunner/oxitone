//! Peak/RMS metering helpers for mixer channels. All functions are RT-safe;
//! meters only write plain state, atomics/rings live in the mixer crate.

/// Absolute peak of a block. RT-safe.
pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |acc, &x| acc.max(x.abs()))
}

/// RMS of a block, computed with an `f64` accumulator. RT-safe.
pub fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum: f64 = buf.iter().map(|&x| (x as f64) * (x as f64)).sum();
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
            let (a0, a1, a2, a3) = (c[0], c[1], c[2], c[3]);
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
        for &x in rem {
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
mod tests {
    use super::*;

    #[test]
    fn peak_and_rms_of_known_block() {
        let buf = [0.5f32, -0.5, 0.5, -0.5];
        assert_eq!(peak(&buf), 0.5);
        assert!((rms(&buf) - 0.5).abs() < 1e-7);
    }

    #[test]
    fn accumulator_matches_single_shot() {
        let a = [0.25f32; 128];
        let b = [-0.75f32; 128];
        let mut m = Meter::new();
        m.add_block(&a);
        m.add_block(&b);
        let expect = (((0.25f64 * 0.25 + 0.75 * 0.75) / 2.0) as f32).sqrt();
        assert!((m.rms() - expect).abs() < 1e-6);
        assert_eq!(m.peak(), 0.75);
        assert_eq!(m.frames(), 256);
        m.reset();
        assert_eq!(m.rms(), 0.0);
    }
}
