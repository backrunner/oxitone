//! Four phases of a symmetric interpolation kernel. The integer phase
//! is a pure delay. The quarter phases are mirror images, so a single
//! pair of even and odd dot products gives their maximum magnitude.

pub(super) struct PhaseBank<const HALF: usize> {
    even: [f64; HALF],
    odd: [f64; HALF],
    midpoint: [f64; HALF],
}

impl<const HALF: usize> PhaseBank<HALF> {
    /// The first argument of `tap` is the position in the input window.
    /// The second selects the 1/4, 1/2 or 3/4 phase, indexed from 1.
    pub(super) fn new(tap: impl Fn(usize, usize) -> f64) -> Self {
        const {
            assert!(HALF > 0 && HALF.is_multiple_of(4));
        }
        let mut bank = Self {
            even: [0.; HALF],
            odd: [0.; HALF],
            midpoint: [0.; HALF],
        };
        for i in 0..HALF {
            let a = tap(i, 1);
            let b = tap(i, 3);
            bank.even[i] = (a + b) * 0.5;
            bank.odd[i] = (a - b) * 0.5;
            bank.midpoint[i] = tap(i, 2);
        }
        bank
    }

    #[inline]
    pub(super) fn maxima<const N: usize>(&self, x: &[f64; N]) -> [f64; 3] {
        const {
            assert!(N == HALF * 2);
        }
        let mut even = [0.; 4];
        let mut odd = [0.; 4];
        let mut midpoint = [0.; 4];
        for group in 0..HALF / 4 {
            for lane in 0..4 {
                let i = 4 * group + lane;
                let sum = x[i] + x[N - 1 - i];
                let diff = x[i] - x[N - 1 - i];
                even[lane] += sum * self.even[i];
                odd[lane] += diff * self.odd[i];
                midpoint[lane] += sum * self.midpoint[i];
            }
        }
        // max(|e + o|, |e - o|) = |e| + |o|. The integer phase is a pure delay.
        let magnitude = |a: [f64; 4]| ((a[0] + a[1]) + (a[2] + a[3])).abs();
        let quarters = magnitude(even) + magnitude(odd);
        [x[HALF - 1].abs(), magnitude(midpoint), quarters]
    }

    pub(super) fn fold<const N: usize>(&self, extended: &[f64], mut peak: f64) -> f64 {
        for window in extended.array_windows::<N>() {
            let [sample, midpoint, quarters] = self.maxima(window);
            peak = peak.max(quarters.max(midpoint).max(sample));
        }
        peak
    }
}
