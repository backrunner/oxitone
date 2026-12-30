//! Parameter-space gesture math shared by dials and graph handles.
use crate::plugin::details::ParameterDetail;
use oxitone_core::wire::{ParameterMapping, ParameterSpec, ParameterUnit};

#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    // A shifted logarithm gives the delay feedback axis an exact zero at its foot.
    log_shift: Option<f64>,
}
impl Range {
    pub fn linear(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            log_shift: None,
        }
    }
    pub fn frequency(max: f64) -> Self {
        Self::logarithmic(20., max)
    }
    pub fn logarithmic(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            log_shift: Some(0.),
        }
    }
    pub fn echo_gain() -> Self {
        Self {
            min: 0.,
            max: 1.,
            log_shift: Some(0.0001),
        }
    }
    /// Zero to `length` occupies one half of a shared log-time ruler. A small
    /// positive shift permits an exact zero at the start of each half.
    pub fn time_half(length: f64, shift: f64, second: bool) -> Self {
        let factor = 1. + length / shift;
        Self {
            min: if second { shift / factor - shift } else { 0. },
            max: if second {
                length
            } else {
                shift * (factor * factor - 1.)
            },
            log_shift: Some(shift),
        }
    }
    pub fn parameter(spec: &ParameterSpec) -> Self {
        Self {
            min: spec.min,
            max: spec.max,
            log_shift: (spec.mapping == Some(ParameterMapping::Log) && spec.min > 0.).then_some(0.),
        }
    }
    pub fn fraction(self, value: f64) -> f64 {
        if let Some(shift) = self.log_shift {
            let min = self.min + shift;
            ((value + shift).max(f64::MIN_POSITIVE) / min).ln() / ((self.max + shift) / min).ln()
        } else {
            (value - self.min) / (self.max - self.min).max(f64::EPSILON)
        }
    }
    pub fn value(self, fraction: f64) -> f64 {
        if let Some(shift) = self.log_shift {
            let min = self.min + shift;
            min * ((self.max + shift) / min).powf(fraction) - shift
        } else {
            self.min + (self.max - self.min) * fraction
        }
    }
}

pub struct Binding {
    pub parameter: ParameterDetail,
    pub range: Range,
    pub horizontal: bool,
    pub pixels: f64,
    fraction: f64,
    source_fraction: f64,
    source_value: f64,
    bounded: bool,
}
/// Continuous controls with a rail use its actual point length. A waveform
/// is a relative scrub surface, so its sensitivity is independent of zoom.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Drag {
    Dial,
    Waveform,
    Fader(f32),
}

impl Drag {
    pub(crate) fn bind(self, parameter: &ParameterDetail) -> Binding {
        let (horizontal, length) = match self {
            Self::Dial => (false, 180.),
            Self::Waveform => (true, 180.),
            Self::Fader(width) => (true, f64::from(width)),
        };
        Binding::new(
            parameter.clone(),
            Range::parameter(&parameter.spec),
            horizontal,
            length,
        )
    }
}

impl Binding {
    pub fn new(parameter: ParameterDetail, range: Range, horizontal: bool, pixels: f64) -> Self {
        let fraction = range.fraction(parameter.value);
        Self {
            source_fraction: fraction,
            source_value: parameter.value,
            parameter,
            range,
            horizontal,
            pixels: pixels.max(1.),
            fraction,
            bounded: false,
        }
    }
    /// Keep the stored source intact until movement, including offsets past the clip.
    pub fn within_display(mut self) -> Self {
        self.bounded = true;
        self.fraction = self.fraction.clamp(0., 1.);
        self
    }
    pub fn advance(&mut self, dx: f64, dy: f64, fine: bool) -> f64 {
        let distance = if self.horizontal { dx } else { -dy };
        // A perpendicular drag must not round or clamp an untouched parameter.
        if distance == 0. {
            return self.parameter.value;
        }
        let spec = &self.parameter.spec;
        let low = self.range.fraction(spec.min);
        let high = self.range.fraction(spec.max);
        let (low, high) = if self.bounded {
            (low.max(0.), high.min(1.))
        } else {
            (low, high)
        };
        self.fraction =
            (self.fraction + distance / self.pixels * if fine { 0.1 } else { 1. }).clamp(low, high);
        // Inverting a log mapping can turn 1000 into 999.9999999999999.
        // Reuse the exact source at the initial position so a return drag
        // cannot create an edit. Never resurrect an out-of-view sample offset.
        if (self.fraction - self.source_fraction).abs() <= 1e-12
            && (!self.bounded || (0.0..=1.0).contains(&self.source_fraction))
        {
            self.fraction = self.source_fraction;
            self.parameter.value = self.source_value;
            return self.source_value;
        }
        let value = self.range.value(self.fraction).clamp(spec.min, spec.max);
        self.parameter.value = if spec.unit == ParameterUnit::Enum {
            value.round()
        } else if self.parameter.host && spec.id == "mix" {
            // Subtracting f32 window coordinates can leave a 70% drag at
            // 0.7000000565. Only remove that noise near a whole percent.
            // Keep the accumulator continuous for slow moves and Shift.
            let percent = (value * 100.).round() / 100.;
            if (value - percent).abs() <= 1e-6 {
                percent
            } else {
                value
            }
        } else {
            value
        };
        self.parameter.value
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/controls/parameter_drag.rs"]
mod tests;
