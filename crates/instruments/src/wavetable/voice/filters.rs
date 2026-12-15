//! Second per-voice SVF. Split keeps A and noise separate from B and C.
use crate::voice_filter::{Coefficients, VoiceFilter};
use oxitone_dsp::biquad::{resonance_q, BiquadKind};

#[derive(Clone, Copy)]
pub struct SecondFilter {
    routing: usize,
    mode: BiquadKind,
    cutoff: f64,
    resonance: f64,
    mix: f32,
}

impl SecondFilter {
    pub fn new(v: &[f64]) -> Self {
        Self {
            routing: v[0] as usize,
            mode: match v[1] as usize {
                1 => BiquadKind::Highpass,
                2 => BiquadKind::Bandpass,
                _ => BiquadKind::Lowpass,
            },
            cutoff: v[2],
            resonance: v[3],
            mix: v[4] as f32,
        }
    }

    pub fn prepare(&self, filters: &mut [VoiceFilter; 2], rate: f64, cutoff: f32, resonance: f32) {
        if self.routing == 0 {
            filters.iter_mut().for_each(VoiceFilter::reset);
            return;
        }
        let hz = (self.cutoff * 2f64.powf(cutoff as f64 * 4.)).clamp(10., rate * 0.49);
        let q = resonance_q((self.resonance + resonance as f64).clamp(0., 1.));
        let coeffs = Coefficients::new(self.mode, rate, hz, q);
        for filter in filters {
            filter.set_coeffs(coeffs);
        }
    }

    #[inline]
    pub fn process(
        &self,
        first: &mut VoiceFilter,
        second: &mut VoiceFilter,
        a: f32,
        b: f32,
        noise: f32,
    ) -> f32 {
        let input = a + b + noise;
        let blend = |x, y| x * (1. - self.mix) + y * self.mix;
        match self.routing {
            1 => {
                let dry = first.next(input);
                blend(dry, second.next(dry))
            }
            2 => blend(first.next(input), second.next(input)),
            3 => blend(first.next(a + noise), second.next(b)),
            _ => first.next(input),
        }
    }
}
