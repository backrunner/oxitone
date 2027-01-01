//! Trapezoidal state-variable filter. Integrator states retain their meaning
//! across cutoff jumps, including a ramp LFO wrapping on a resonant voice.
use oxitone_dsp::biquad::BiquadKind;

/// Filter controls that can move in a straight line: the warped cutoff and the damping.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Tuning {
    g: f64,
    damping: f64,
    mode: BiquadKind,
}

impl Tuning {
    pub(crate) fn new(mode: BiquadKind, rate: f64, hz: f64, q: f64) -> Self {
        Self {
            g: (std::f64::consts::PI * (hz / rate).min(0.49)).tan(),
            damping: 1. / q,
            mode,
        }
    }

    #[inline(always)]
    pub(crate) fn coefficients(self) -> Coefficients {
        let Self { g, damping, mode } = self;
        let a1 = 1. / (1. + g * (g + damping));
        let a2 = g * a1;
        Coefficients {
            a1,
            a2,
            a3: g * a2,
            damping,
            mode,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Coefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    damping: f64,
    mode: BiquadKind,
}

/// A stereo pair's tuning on its way from one control tick to the next.
#[derive(Clone, Copy)]
pub(crate) struct FilterRamp {
    from: Option<Tuning>,
    to: Option<Tuning>,
}

impl FilterRamp {
    pub(crate) const fn new() -> Self {
        Self {
            from: None,
            to: None,
        }
    }

    pub(crate) fn snap(&mut self, tuning: Option<Tuning>) {
        *self = Self {
            from: tuning,
            to: tuning,
        };
    }

    /// Head for `to` from the current tuning. Changing the filter type takes effect at once.
    pub(crate) fn aim(&mut self, left: f64, to: Option<Tuning>) {
        let from = match (self.at(left), to) {
            (Some(from), Some(to)) if from.mode == to.mode => Some(from),
            _ => to,
        };
        *self = Self { from, to };
    }

    #[inline(always)]
    fn at(&self, left: f64) -> Option<Tuning> {
        let (from, to) = (self.from?, self.to?);
        Some(Tuning {
            g: to.g + (from.g - to.g) * left,
            damping: to.damping + (from.damping - to.damping) * left,
            mode: to.mode,
        })
    }

    #[inline(always)]
    pub(crate) fn is_moving(&self) -> bool {
        self.from != self.to
    }

    /// Tune both channels for the sample with the share `left` of the tick to go.
    #[inline(always)]
    pub(crate) fn tune(&self, left: f64, filters: [&mut VoiceFilter; 2]) {
        let coefficients = self.at(left).map(Tuning::coefficients);
        for filter in filters {
            filter.set_optional(coefficients);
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
