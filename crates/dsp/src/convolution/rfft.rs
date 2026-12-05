//! 512-point real FFT (implemented via 256-point complex FFT) and 16-byte
//! aligned SoA half-spectrum storage for SIMD-friendly frequency-domain MAC.

use std::sync::OnceLock;

pub(super) const PART: usize = 256;
pub(super) const SIZE: usize = PART * 2;
pub(super) const HALF: usize = PART / 2;

#[derive(Clone, Copy, Default)]
pub(super) struct Complex {
    pub(super) re: f32,
    pub(super) im: f32,
}

impl Complex {
    #[inline(always)]
    fn mul(self, b: Self) -> Self {
        Self {
            re: self.re * b.re - self.im * b.im,
            im: self.re * b.im + self.im * b.re,
        }
    }
}

/// 16-byte aligned Structure-of-Arrays half-spectrum for a 512-point real FFT.
/// `dc` holds bin 0 (real), `nyq` holds bin 256 (real), and `re[k - 1]`/`im[k - 1]`
/// hold complex bins `k = 1..=255` (slot 255 is 0.0 padding for 4-wide SIMD).
#[repr(C, align(16))]
#[derive(Clone)]
pub(super) struct HalfSpectrum {
    pub(super) dc: f32,
    pub(super) nyq: f32,
    pub(super) re: [f32; PART],
    pub(super) im: [f32; PART],
}

impl Default for HalfSpectrum {
    fn default() -> Self {
        Self {
            dc: 0.0,
            nyq: 0.0,
            re: [0.0; PART],
            im: [0.0; PART],
        }
    }
}

impl HalfSpectrum {
    #[inline]
    pub(super) fn clear(&mut self) {
        self.dc = 0.0;
        self.nyq = 0.0;
        self.re.fill(0.0);
        self.im.fill(0.0);
    }
}

/// Precomputed tables for a 256-point complex FFT plus 512-point real unpack/pack.
pub(super) struct RealFft512 {
    roots_256: [Complex; HALF],
    unpack_roots: [Complex; HALF],
    reverse_256: [usize; PART],
}

impl RealFft512 {
    pub(super) fn shared() -> &'static Self {
        static PLAN: OnceLock<RealFft512> = OnceLock::new();
        PLAN.get_or_init(|| Self {
            roots_256: std::array::from_fn(|i| {
                let (s, c) = (-std::f64::consts::TAU * i as f64 / PART as f64).sin_cos();
                Complex {
                    re: c as f32,
                    im: s as f32,
                }
            }),
            unpack_roots: std::array::from_fn(|i| {
                let (s, c) = (-std::f64::consts::TAU * i as f64 / SIZE as f64).sin_cos();
                Complex {
                    re: c as f32,
                    im: s as f32,
                }
            }),
            reverse_256: std::array::from_fn(|i| i.reverse_bits() >> (usize::BITS - 8)),
        })
    }

    fn cfft_256(&self, data: &mut [Complex; PART], inverse: bool) {
        for i in 0..PART {
            let r = self.reverse_256[i];
            if i < r {
                data.swap(i, r);
            }
        }
        let mut length = 2;
        while length <= PART {
            let half = length / 2;
            let stride = PART / length;
            for start in (0..PART).step_by(length) {
                for j in 0..half {
                    let mut root = self.roots_256[j * stride];
                    if inverse {
                        root.im = -root.im;
                    }
                    let b = data[start + j + half].mul(root);
                    let a = data[start + j];
                    data[start + j] = Complex {
                        re: a.re + b.re,
                        im: a.im + b.im,
                    };
                    data[start + j + half] = Complex {
                        re: a.re - b.re,
                        im: a.im - b.im,
                    };
                }
            }
            length *= 2;
        }
        if inverse {
            let scale = 1.0 / PART as f32;
            for x in data {
                x.re *= scale;
                x.im *= scale;
            }
        }
    }

    /// Forward 512-point real FFT of `[input[0..256], 0..256]` into SoA `out`.
    pub(super) fn forward_zero_padded(
        &self,
        input: &[f32],
        buf: &mut [Complex; PART],
        out: &mut HalfSpectrum,
    ) {
        buf.fill(Complex::default());
        let pairs = input.len() / 2;
        for k in 0..pairs {
            buf[k] = Complex {
                re: input[2 * k],
                im: input[2 * k + 1],
            };
        }
        if input.len() % 2 == 1 {
            buf[pairs] = Complex {
                re: input[input.len() - 1],
                im: 0.0,
            };
        }
        self.cfft_256(buf, false);
        out.dc = buf[0].re + buf[0].im;
        out.nyq = buf[0].re - buf[0].im;
        out.re[HALF - 1] = buf[HALF].re;
        out.im[HALF - 1] = -buf[HALF].im;
        out.re[PART - 1] = 0.0;
        out.im[PART - 1] = 0.0;
        for k in 1..HALF {
            let a = buf[k];
            let b_raw = buf[PART - k];
            let er = 0.5 * (a.re + b_raw.re);
            let ei = 0.5 * (a.im - b_raw.im);
            let or = 0.5 * (a.im + b_raw.im);
            let oi = 0.5 * (b_raw.re - a.re);
            let w = self.unpack_roots[k];
            let tr = w.re * or - w.im * oi;
            let ti = w.re * oi + w.im * or;
            out.re[k - 1] = er + tr;
            out.im[k - 1] = ei + ti;
            let mk = PART - k;
            out.re[mk - 1] = er - tr;
            out.im[mk - 1] = -(ei - ti);
        }
    }

    /// Inverse 512-point real FFT from SoA `spec`, returning 256 even/odd pairs in `buf`.
    pub(super) fn inverse(&self, spec: &HalfSpectrum, buf: &mut [Complex; PART]) {
        buf[0] = Complex {
            re: 0.5 * (spec.dc + spec.nyq),
            im: 0.5 * (spec.dc - spec.nyq),
        };
        buf[HALF] = Complex {
            re: spec.re[HALF - 1],
            im: -spec.im[HALF - 1],
        };
        for k in 1..HALF {
            let mk = PART - k;
            let xr = spec.re[k - 1];
            let xi = spec.im[k - 1];
            let yr = spec.re[mk - 1];
            let yi = spec.im[mk - 1];
            let er = 0.5 * (xr + yr);
            let ei = 0.5 * (xi - yi);
            let tr = 0.5 * (xr - yr);
            let ti = 0.5 * (xi + yi);
            let w = self.unpack_roots[k];
            // Multiply by conj(W_512^k) = (w.re, -w.im).
            let or = w.re * tr + w.im * ti;
            let oi = w.re * ti - w.im * tr;
            buf[k] = Complex {
                re: er - oi,
                im: ei + or,
            };
            buf[mk] = Complex {
                re: er + oi,
                im: -ei + or,
            };
        }
        self.cfft_256(buf, true);
    }
}
