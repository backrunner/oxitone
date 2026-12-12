//! Cascaded first-order cuts for wet returns and feedback paths. Trapezoidal
//! integration puts each corner at -3.01 dB and keeps the passband at unity.
use oxitone_dsp::ftz::flush_denormal_f64;

#[derive(Default)]
pub(crate) struct WetTone {
    hz: [f64; 2],
    coeff: [f64; 2],
    state: [[f64; 2]; 2],
    bypass: [f64; 2],
}

impl WetTone {
    /// High-pass at 20 Hz and low-pass at 20 kHz are bypass endpoints.
    /// Blend the last few percent to avoid switching an active filter abruptly.
    #[inline]
    pub fn tune(&mut self, rate: f64, hp: f64, lp: f64) {
        if self.hz == [hp, lp] {
            return;
        }
        self.hz = [hp, lp];
        self.coeff = self.hz.map(|f| {
            let g = (std::f64::consts::PI * (f / rate).min(0.49)).tan();
            g / (1. + g)
        });
        self.bypass = [
            (21. - hp).clamp(0., 1.),
            ((lp - 19000.) / 1000.).clamp(0., 1.),
        ];
    }

    #[inline]
    fn lowpass(input: f64, state: &mut f64, g: f64) -> f64 {
        let delta = (input - *state) * g;
        let low = *state + delta;
        *state = flush_denormal_f64(low + delta);
        low
    }

    #[inline]
    pub fn next(&mut self, ch: usize, x: f32) -> f32 {
        let x = if x.is_finite() { x as f64 } else { 0. };
        let low = Self::lowpass(x, &mut self.state[ch][0], self.coeff[0]);
        let high = x - (1. - self.bypass[0]) * low;
        let filtered = Self::lowpass(high, &mut self.state[ch][1], self.coeff[1]);
        (filtered + self.bypass[1] * (high - filtered)) as f32
    }
}
