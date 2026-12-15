//! Trapezoidal state-variable filter. Integrator states retain their meaning
//! across cutoff jumps, including a ramp LFO wrapping on a resonant voice.
use oxitone_dsp::biquad::BiquadKind;

#[derive(Clone, Copy)]
pub(crate) struct Coefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    damping: f64,
    mode: BiquadKind,
}

impl Coefficients {
    pub(crate) fn new(mode: BiquadKind, rate: f64, hz: f64, q: f64) -> Self {
        let g = (std::f64::consts::PI * (hz / rate).min(0.49)).tan();
        let damping = 1. / q;
        let a1 = 1. / (1. + g * (g + damping));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            damping,
            mode,
        }
    }
}

pub(crate) struct VoiceFilter {
    c: Coefficients,
    bypass: bool,
    band: f64,
    low: f64,
}

impl VoiceFilter {
    pub(crate) fn new() -> Self {
        // The first control tick supplies the actual coefficients.
        Self {
            bypass: false,
            c: Coefficients {
                a1: 0.,
                a2: 0.,
                a3: 0.,
                damping: 0.,
                mode: BiquadKind::Lowpass,
            },
            band: 0.,
            low: 0.,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.band = 0.;
        self.low = 0.;
    }

    pub(crate) fn set_coeffs(&mut self, c: Coefficients) {
        self.bypass = false;
        self.c = c;
    }

    pub(crate) fn set_optional(&mut self, c: Option<Coefficients>) {
        if let Some(c) = c {
            self.set_coeffs(c);
        } else {
            self.reset();
            self.bypass = true;
        }
    }

    #[inline(always)]
    pub(crate) fn next(&mut self, input: f32) -> f32 {
        if self.bypass {
            return input;
        }
        let c = self.c;
        let residual = input as f64 - self.low;
        let band = c.a1 * self.band + c.a2 * residual;
        let low = self.low + c.a2 * self.band + c.a3 * residual;
        self.band = flush(2. * band - self.band);
        self.low = flush(2. * low - self.low);
        match c.mode {
            BiquadKind::Bandpass => (c.damping * band) as f32,
            BiquadKind::Highpass => (input as f64 - c.damping * band - low) as f32,
            _ => low as f32,
        }
    }
}

#[inline(always)]
fn flush(x: f64) -> f64 {
    if x.abs() >= 1e-20 && x.is_finite() {
        x
    } else {
        0.
    }
}

#[cfg(test)]
#[path = "../tests/unit/voice_filter.rs"]
mod tests;
