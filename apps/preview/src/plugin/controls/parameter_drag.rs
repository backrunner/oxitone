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
    bounded: bool,
}
impl Binding {
    pub fn new(parameter: ParameterDetail, range: Range, horizontal: bool, pixels: f64) -> Self {
        let fraction = range.fraction(parameter.value);
        Self {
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
        let value = self.range.value(self.fraction).clamp(spec.min, spec.max);
        self.parameter.value = if spec.unit == ParameterUnit::Enum {
            value.round()
        } else {
            value
        };
        self.parameter.value
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/controls/parameter_drag.rs"]
mod tests;
