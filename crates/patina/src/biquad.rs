//! Double-precision Direct-Form II Transposed stereo RBJ biquad primitives.

#[inline(always)]
fn flush(x: f64) -> f64 {
    if x.abs() < 1e-24 {
        0.0
    } else {
        x
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FilterKind {
    Lowpass,
    Highpass,
    Peak,
    LowShelf,
    HighShelf,
}

#[derive(Clone, Copy)]
pub(crate) struct Coeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Default for Coeffs {
    fn default() -> Self {
        Self::unity()
    }
}

impl Coeffs {
    pub const fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn design(kind: FilterKind, rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let nyq = (rate * 0.47).max(100.0);
        let f = freq_hz.clamp(10.0, nyq);
        let q = q.clamp(0.2, 12.0);
        let w0 = std::f64::consts::TAU * f / rate;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::Lowpass => {
                let b1 = 1.0 - cos_w;
                let b0 = 0.5 * b1;
                (b0, b1, b0, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
            }
            FilterKind::Highpass => {
                let b0 = 0.5 * (1.0 + cos_w);
                let b1 = -(1.0 + cos_w);
                (b0, b1, b0, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
            }
            FilterKind::Peak => {
                if gain_db.abs() < 1e-4 {
                    return Self::unity();
                }
                let a = 10.0_f64.powf(gain_db / 40.0);
                (
                    1.0 + alpha * a,
                    -2.0 * cos_w,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * cos_w,
                    1.0 - alpha / a,
                )
            }
            FilterKind::LowShelf => {
                if gain_db.abs() < 1e-4 {
                    return Self::unity();
                }
                let a = 10.0_f64.powf(gain_db / 40.0);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                let ap1 = a + 1.0;
                let am1 = a - 1.0;
                (
                    a * (ap1 - am1 * cos_w + two_sqrt_a_alpha),
                    2.0 * a * (am1 - ap1 * cos_w),
                    a * (ap1 - am1 * cos_w - two_sqrt_a_alpha),
                    ap1 + am1 * cos_w + two_sqrt_a_alpha,
                    -2.0 * (am1 + ap1 * cos_w),
                    ap1 + am1 * cos_w - two_sqrt_a_alpha,
                )
            }
            FilterKind::HighShelf => {
                if gain_db.abs() < 1e-4 {
                    return Self::unity();
                }
                let a = 10.0_f64.powf(gain_db / 40.0);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                let ap1 = a + 1.0;
                let am1 = a - 1.0;
                (
                    a * (ap1 + am1 * cos_w + two_sqrt_a_alpha),
                    -2.0 * a * (am1 + ap1 * cos_w),
                    a * (ap1 + am1 * cos_w - two_sqrt_a_alpha),
                    ap1 - am1 * cos_w + two_sqrt_a_alpha,
                    2.0 * (am1 - ap1 * cos_w),
                    ap1 - am1 * cos_w - two_sqrt_a_alpha,
                )
            }
        };

        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct StereoBiquad {
    z1: [f64; 2],
    z2: [f64; 2],
}

impl StereoBiquad {
    pub fn reset(&mut self) {
        self.z1 = [0.0; 2];
        self.z2 = [0.0; 2];
    }

    #[inline]
    pub fn process(&mut self, frame: [f64; 2], c: &Coeffs) -> [f64; 2] {
        let mut out = [0.0; 2];
        for (ch, &x) in frame.iter().enumerate() {
            let y = c.b0 * x + self.z1[ch];
            self.z1[ch] = flush(c.b1 * x - c.a1 * y + self.z2[ch]);
            self.z2[ch] = flush(c.b2 * x - c.a2 * y);
            out[ch] = y;
        }
        out
    }
}
