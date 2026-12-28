//! Shared preallocated fractional delay with passive third-order Lagrange
//! interpolation (|H(w)| <= 1 across the band, safe inside feedback loops).
//! Writes and reads never allocate.

/// Passive third-order Lagrange interpolation at offset `d ∈ [0, 1]` between
/// `y0` (at 0) and `y1` (at 1), with neighbors `ym1` (at -1) and `y2` (at +2).
#[inline]
pub(crate) fn lagrange3(ym1: f32, y0: f32, y1: f32, y2: f32, d: f32) -> f32 {
    let (a, b, c, e) = (d + 1.0, d, d - 1.0, d - 2.0);
    ym1 * (-b * c * e / 6.0)
        + y0 * (a * c * e / 2.0)
        + y1 * (-a * b * e / 2.0)
        + y2 * (a * b * c / 6.0)
}

/// Read a circular delay line (write head `pos`) at `delay` frames in
/// the past using third-order Lagrange interpolation (falling back to linear
/// when `delay < 2`). Wrap indices by capacity, including after a reset.
/// Only the written prefix may be read. Each tap outside it is silence.
#[inline]
pub(crate) fn read_ring_lagrange3(written: &[f32], len: usize, pos: usize, delay: f64) -> f32 {
    let tap = |i: usize| written.get(i).copied().unwrap_or(0.);
    let max_d = (len.saturating_sub(3)).max(1) as f64;
    let delay = delay.clamp(1.0, max_d);
    let read = pos as f64 - delay + len as f64;
    let i0 = read as usize % len;
    let d = read.fract() as f32;
    let i1 = (i0 + 1) % len;
    if delay < 2.0 || len < 4 {
        return tap(i0) * (1.0 - d) + tap(i1) * d;
    }
    let im1 = (i0 + len - 1) % len;
    let i2 = (i0 + 2) % len;
    lagrange3(tap(im1), tap(i0), tap(i1), tap(i2), d)
}

#[cfg(feature = "effects-full")]
pub(crate) struct FractionalDelay {
    data: Vec<f32>,
    position: usize,
}
#[cfg(feature = "effects-full")]
impl FractionalDelay {
    pub fn new(frames: usize) -> Self {
        Self {
            data: vec![0.; frames.max(8)],
            position: 0,
        }
    }
    /// Delay >= 1; call before push. Uses passive third-order Lagrange
    /// interpolation for delays >= 2 (preserving high-frequency clarity without
    /// exceeding unity gain in feedback).
    #[inline]
    pub fn read(&self, delay: f64) -> f32 {
        let len = self.data.len();
        let delay = delay.clamp(1., (len - 3) as f64);
        let whole = delay as usize;
        let frac = (delay - whole as f64) as f32;
        if whole < 2 {
            let a = (self.position + len - whole) % len;
            let b = (a + len - 1) % len;
            return self.data[a] + (self.data[b] - self.data[a]) * frac;
        }
        let ym1 = self.data[(self.position + len - (whole - 1)) % len];
        let y0 = self.data[(self.position + len - whole) % len];
        let y1 = self.data[(self.position + len - (whole + 1)) % len];
        let y2 = self.data[(self.position + len - (whole + 2)) % len];
        lagrange3(ym1, y0, y1, y2, frac)
    }
    #[inline]
    pub fn push(&mut self, value: f32) {
        self.data[self.position] = oxitone_dsp::ftz::flush_denormal(value);
        self.position = (self.position + 1) % self.data.len();
    }
    pub fn reset(&mut self) {
        self.data.fill(0.);
        self.position = 0;
    }
}
