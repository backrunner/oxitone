//! Shared preallocated fractional delay with passive third-order Lagrange
//! interpolation (|H(w)| <= 1 across the band, safe inside feedback loops).
//! Writes and reads never allocate.

/// Read a fractional delay before the current sample is written. Only the
/// written prefix is valid after reset, but offsets wrap at full capacity.
/// Keep the fractional phase independent of the ring address and length.
#[inline]
pub(crate) fn read_ring_lagrange3(written: &[f32], len: usize, pos: usize, delay: f64) -> f32 {
    let tap = |i: usize| written.get(i).copied().unwrap_or(0.);
    let prev = |i: usize| if i == 0 { len - 1 } else { i - 1 };
    let delay = delay.clamp(1., len.saturating_sub(3).max(1) as f64);
    let whole = delay as usize;
    let d = delay - whole as f64;
    let i0 = if whole <= pos {
        pos - whole
    } else {
        len - (whole - pos)
    };
    let y0 = tap(i0);
    if d == 0. {
        return y0;
    }
    let i1 = prev(i0);
    let y1 = tap(i1);
    if whole < 2 {
        return oxitone_dsp::gain_pan::mix_dry_wet(y0, y1, d);
    }

    // Third-order Lagrange interpolation between offsets 0 and 1, using
    // neighbors at -1 and 2. Accumulate in f64 and round the result once.
    let im1 = if i0 + 1 == len { 0 } else { i0 + 1 };
    let ym1 = f64::from(tap(im1));
    let y2 = f64::from(tap(prev(i1)));
    let (a, b, c) = (d + 1., 1. - d, 2. - d);
    let center = (f64::from(y0) * b + f64::from(y1) * d) * (a * c * 0.5);
    let edges = (ym1 * c + y2 * a) * (d * b / 6.);
    (center - edges) as f32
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
        read_ring_lagrange3(&self.data, self.data.len(), self.position, delay)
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

#[cfg(test)]
#[path = "../../../tests/unit/effects/common/fractional.rs"]
mod tests;
