//! RBJ biquad family. Coefficients are computed in `f64` (`design`); the
//! default processor keeps `f32` state, and `BiquadF64` keeps `f64` state
//! for low cutoffs where `f32` coefficients/state diverge
//! (03-audio-runtime-spec.md §数值精度). All `next`/`process` are RT-safe.

use core::f64::consts::PI;

use crate::ftz::{flush_denormal, flush_denormal_f64};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiquadKind {
    Lowpass,
    Highpass,
    /// Constant 0 dB peak gain.
    Bandpass,
    Notch,
    Allpass,
    Peak,
    LowShelf,
    HighShelf,
}

/// Normalized coefficients (`a0 == 1`), always `f64`.
#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

/// Q of a synthesizer filter for a resonance of 0..1. Zero is a Butterworth response, flat up to
/// the cutoff with no droop below it. One is a 20 dB peak.
#[inline]
pub fn resonance_q(resonance: f64) -> f64 {
    use std::f64::consts::FRAC_1_SQRT_2;
    FRAC_1_SQRT_2 + (10.0 - FRAC_1_SQRT_2) * resonance.clamp(0.0, 1.0)
}

/// RBJ audio-eq-cookbook design. `gain_db` is used by Peak/LowShelf/
/// HighShelf. `cutoff_hz` is clamped to (0, 0.49 * fs], `q` to > 1e-3.
/// Control-thread/prepare only (transcendental math).
pub fn design(
    kind: BiquadKind,
    sample_rate: f64,
    cutoff_hz: f64,
    q: f64,
    gain_db: f64,
) -> BiquadCoeffs {
    let nyquist_guard = (sample_rate * 0.49).max(1e-3);
    let f = cutoff_hz.clamp(1e-3, nyquist_guard);
    let q = q.max(1e-3);
    let w0 = 2.0 * PI * f / sample_rate;
    let (sin, cos) = w0.sin_cos();
    let alpha = sin / (2.0 * q);
    let a = 10f64.powf(gain_db / 40.0);
    let sa = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match kind {
        BiquadKind::Lowpass => (
            (1.0 - cos) / 2.0,
            1.0 - cos,
            (1.0 - cos) / 2.0,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        BiquadKind::Highpass => (
            (1.0 + cos) / 2.0,
            -(1.0 + cos),
            (1.0 + cos) / 2.0,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        BiquadKind::Bandpass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
        BiquadKind::Notch => (1.0, -2.0 * cos, 1.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
        BiquadKind::Allpass => (
            1.0 - alpha,
            -2.0 * cos,
            1.0 + alpha,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        BiquadKind::Peak => (
            1.0 + alpha * a,
            -2.0 * cos,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos,
            1.0 - alpha / a,
        ),
        BiquadKind::LowShelf => (
            a * ((a + 1.0) - (a - 1.0) * cos + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
            a * ((a + 1.0) - (a - 1.0) * cos - sa),
            (a + 1.0) + (a - 1.0) * cos + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos),
            (a + 1.0) + (a - 1.0) * cos - sa,
        ),
        BiquadKind::HighShelf => (
            a * ((a + 1.0) + (a - 1.0) * cos + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
            a * ((a + 1.0) + (a - 1.0) * cos - sa),
            (a + 1.0) - (a - 1.0) * cos + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * cos),
            (a + 1.0) - (a - 1.0) * cos - sa,
        ),
    };
    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

/// Transposed direct-form-II biquad with `f32` state. States are flushed to
/// zero on entry into the subnormal range. RT-safe.
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    s1: f32,
    s2: f32,
}

impl Biquad {
    pub fn new(coeffs: BiquadCoeffs) -> Self {
        let mut b = Self {
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        };
        b.set_coeffs(coeffs);
        b
    }

    /// Block-boundary coefficient update (control rate).
    pub fn set_coeffs(&mut self, c: BiquadCoeffs) {
        self.b0 = c.b0 as f32;
        self.b1 = c.b1 as f32;
        self.b2 = c.b2 as f32;
        self.a1 = c.a1 as f32;
        self.a2 = c.a2 as f32;
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline(always)]
    pub fn is_silent(&self) -> bool {
        self.s1 == 0.0 && self.s2 == 0.0
    }

    #[inline]
    pub fn next(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.s1;
        self.s1 = flush_denormal(self.b1 * x - self.a1 * y + self.s2);
        self.s2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }

    /// In-place block processing. RT-safe.
    pub fn process(&mut self, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            *x = self.next(*x);
        }
    }
}

/// `f64`-state variant for low cutoffs (03-audio-runtime-spec.md §数值精度).
/// Quiet low-frequency sections rely on both feedback states, even when
/// one briefly crosses zero. Flush only non-finite or subnormal states.
pub struct BiquadF64 {
    coeffs: BiquadCoeffs,
    s1: f64,
    s2: f64,
}

impl BiquadF64 {
    pub fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            s1: 0.0,
            s2: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline(always)]
    pub fn is_silent(&self) -> bool {
        self.s1 == 0.0 && self.s2 == 0.0
    }

    #[inline]
    pub fn next(&mut self, x: f32) -> f32 {
        self.next_f64(f64::from(x)) as f32
    }

    /// Cascade sections without rounding the intermediate signal to PCM.
    #[inline]
    pub(crate) fn next_f64(&mut self, x: f64) -> f64 {
        let c = &self.coeffs;
        let y = c.b0 * x + self.s1;
        self.s1 = flush_denormal_f64(c.b1 * x - c.a1 * y + self.s2);
        self.s2 = flush_denormal_f64(c.b2 * x - c.a2 * y);
        y
    }

    /// In-place block processing. RT-safe.
    pub fn process(&mut self, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            *x = self.next(*x);
        }
    }
}

/// Process a stereo block through the paired left/right `BiquadF64`
/// instances of one band in a single loop. Each channel applies exactly the
/// same per-sample operations in the same order as [`BiquadF64::process`]
/// (bit-identical output); interleaving the two independent recurrences lets
/// the CPU overlap their loop-carried latencies. RT-safe.
pub fn process_stereo_f64(
    left: &mut BiquadF64,
    right: &mut BiquadF64,
    left_buf: &mut [f32],
    right_buf: &mut [f32],
) {
    debug_assert_eq!(left_buf.len(), right_buf.len());
    for (x, y) in left_buf.iter_mut().zip(right_buf.iter_mut()) {
        let xl = *x;
        let xr = *y;
        *x = left.next(xl);
        *y = right.next(xr);
    }
}

#[cfg(test)]
#[path = "../tests/unit/biquad.rs"]
mod tests;
