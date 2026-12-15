//! Deterministic 32-bit xorshift PRNG and smooth output ceiling for noise generation.

#[inline]
pub(crate) fn soft_bound(x: f64) -> f64 {
    let ax = x.abs();
    if ax <= 0.85 {
        x
    } else {
        x.signum() * (0.85 + 0.15 * ((ax - 0.85) / 0.15).tanh())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Prng32 {
    state: u32,
}

impl Prng32 {
    pub(crate) fn from_seed(raw: u32) -> Self {
        let mut z = raw.wrapping_add(0x9E37_79B9);
        z = (z ^ (z >> 16)).wrapping_mul(0x85EB_CA6B);
        z = (z ^ (z >> 13)).wrapping_mul(0xC2B2_AE35);
        let state = z ^ (z >> 16);
        Self {
            state: if state == 0 { 0x6D2B_79F5 } else { state },
        }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Uniform random value in `[0.0, 1.0)`.
    #[inline]
    pub(crate) fn next_unit01(&mut self) -> f64 {
        f64::from(self.next_u32() >> 8) * (1.0 / 16_777_216.0)
    }

    /// Uniform bipolar value in `[-1.0, 1.0)`.
    #[inline]
    pub(crate) fn next_bipolar(&mut self) -> f64 {
        self.next_unit01() * 2.0 - 1.0
    }
}
