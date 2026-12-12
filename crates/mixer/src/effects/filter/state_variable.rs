//! Topology-preserving transform of a two-integrator state-variable filter.
//! The two capacitor states remain meaningful when frequency or Q changes.
//! Use a weighted sum of input, band and low to match the static RBJ response.
use oxitone_dsp::{biquad::BiquadKind, ftz::flush_denormal_f64};
use std::f64::consts::PI;

#[derive(Default, Clone, Copy)]
pub(super) struct Response {
    a1: f64,
    a2: f64,
    a3: f64,
    mix: [f64; 3],
}

impl Response {
    pub fn new(kind: BiquadKind, rate: f64, hz: f64, q: f64, gain_db: f64) -> Self {
        use BiquadKind::*;
        let mut g = (PI * (hz / rate).min(0.49)).tan();
        let mut k = q.recip();
        let mix = match kind {
            Lowpass => [0., 0., 1.],
            Highpass => [1., -k, -1.],
            Bandpass => [0., k, 0.],
            Notch => [1., -k, 0.],
            Allpass => [1., -2. * k, 0.],
            Peak | LowShelf | HighShelf => {
                let a = 10f64.powf(gain_db / 40.);
                match kind {
                    Peak => {
                        k /= a;
                        [1., k * (a * a - 1.), 0.]
                    }
                    LowShelf => {
                        g /= a.sqrt();
                        [1., k * (a - 1.), a * a - 1.]
                    }
                    _ => {
                        g *= a.sqrt();
                        [a * a, k * a * (1. - a), 1. - a * a]
                    }
                }
            }
        };
        let a1 = (1. + g * (g + k)).recip();
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            mix,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Stage {
    band: f64,
    low: f64,
}

impl Stage {
    #[inline]
    pub fn next(&mut self, input: f32, response: &Response) -> f32 {
        let x = input as f64;
        if !x.is_finite() {
            *self = Self::default();
            return 0.;
        }
        let v = x - self.low;
        let band = response.a1 * self.band + response.a2 * v;
        let low = self.low + response.a2 * self.band + response.a3 * v;
        self.band = flush_denormal_f64(2. * band - self.band);
        self.low = flush_denormal_f64(2. * low - self.low);
        let [dry, bp, lp] = response.mix;
        (dry * x + bp * band + lp * low) as f32
    }
}
