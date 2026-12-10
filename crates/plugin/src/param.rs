//! Safe `const`-constructible parameter specifications for Oxitone Plugin ABI 1.0.

use std::ffi::CStr;

use crate::abi::{
    OxiParamSpecV1, OXI_AUDIO_RATE, OXI_BEATS, OXI_CONTROL_RATE, OXI_DB, OXI_ENUM, OXI_HZ,
    OXI_MAP_BIPOLAR, OXI_MAP_DEFAULT, OXI_MAP_ENUM, OXI_MAP_LINEAR, OXI_MAP_LOG, OXI_NORMALIZED,
    OXI_SECONDS, OXI_SEMITONES, OXI_SMOOTH_LINEAR, OXI_SMOOTH_NONE, OXI_SMOOTH_ONE_POLE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamUnit {
    Normalized,
    Db,
    Hz,
    Semitones,
    Seconds,
    Beats,
    Enum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Smoothing {
    None,
    Linear,
    OnePole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamRate {
    Control,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamMapping {
    Default,
    Linear,
    Log,
    Bipolar,
    Enum,
}

/// Safe parameter specification backed by `&'static CStr` literals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    pub(crate) id: &'static CStr,
    pub(crate) label: &'static CStr,
    pub(crate) unit: ParamUnit,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) default_value: f64,
    pub(crate) smoothing: Smoothing,
    pub(crate) rate: ParamRate,
    pub(crate) automatable: bool,
    pub(crate) mapping: ParamMapping,
}

impl ParamSpec {
    pub const fn new(
        id: &'static CStr,
        label: &'static CStr,
        min: f64,
        max: f64,
        default_value: f64,
    ) -> Self {
        Self {
            id,
            label,
            unit: ParamUnit::Normalized,
            min,
            max,
            default_value,
            smoothing: Smoothing::None,
            rate: ParamRate::Control,
            automatable: true,
            mapping: ParamMapping::Linear,
        }
    }

    pub const fn unit(mut self, unit: ParamUnit) -> Self {
        self.unit = unit;
        self
    }

    pub const fn smoothing(mut self, smoothing: Smoothing) -> Self {
        self.smoothing = smoothing;
        self
    }

    pub const fn rate(mut self, rate: ParamRate) -> Self {
        self.rate = rate;
        self
    }

    pub const fn automatable(mut self, automatable: bool) -> Self {
        self.automatable = automatable;
        self
    }

    pub const fn mapping(mut self, mapping: ParamMapping) -> Self {
        self.mapping = mapping;
        self
    }

    pub const fn id(&self) -> &'static CStr {
        self.id
    }

    pub const fn label(&self) -> &'static CStr {
        self.label
    }

    pub const fn unit_kind(&self) -> ParamUnit {
        self.unit
    }

    pub const fn min(&self) -> f64 {
        self.min
    }

    pub const fn max(&self) -> f64 {
        self.max
    }

    pub const fn default_value(&self) -> f64 {
        self.default_value
    }

    pub const fn smoothing_kind(&self) -> Smoothing {
        self.smoothing
    }

    pub const fn rate_kind(&self) -> ParamRate {
        self.rate
    }

    pub const fn is_automatable(&self) -> bool {
        self.automatable
    }

    pub const fn mapping_kind(&self) -> ParamMapping {
        self.mapping
    }

    pub(crate) const fn to_raw(&self) -> OxiParamSpecV1 {
        assert!(
            !self.id.to_bytes().is_empty(),
            "parameter id must be non-empty"
        );
        assert!(
            std::str::from_utf8(self.id.to_bytes()).is_ok(),
            "parameter id must be valid UTF-8"
        );
        assert!(
            std::str::from_utf8(self.label.to_bytes()).is_ok(),
            "parameter label must be valid UTF-8"
        );
        assert!(
            self.min.is_finite() && self.max.is_finite() && self.default_value.is_finite(),
            "parameter bounds and default must be finite"
        );
        assert!(self.min <= self.max, "parameter min must be <= max");
        assert!(
            self.default_value >= self.min && self.default_value <= self.max,
            "parameter default must fall inside min..=max"
        );
        let is_enum =
            matches!(self.unit, ParamUnit::Enum) || matches!(self.mapping, ParamMapping::Enum);
        if is_enum {
            assert!(
                matches!(self.unit, ParamUnit::Enum) && matches!(self.mapping, ParamMapping::Enum),
                "enum parameters must pair ParamUnit::Enum with ParamMapping::Enum"
            );
            assert!(
                matches!(self.smoothing, Smoothing::None),
                "enum parameters must use Smoothing::None"
            );
            assert!(
                self.min % 1.0 == 0.0 && self.max % 1.0 == 0.0,
                "enum parameter bounds must be integer values"
            );
        }
        match self.mapping {
            ParamMapping::Log => assert!(self.min > 0.0, "log mapping requires min > 0"),
            ParamMapping::Bipolar => {
                assert!(
                    self.min < 0.0 && self.max > 0.0,
                    "bipolar mapping requires min < 0 < max"
                );
            }
            _ => {}
        }

        OxiParamSpecV1 {
            id: self.id.as_ptr(),
            label: self.label.as_ptr(),
            unit: match self.unit {
                ParamUnit::Normalized => OXI_NORMALIZED,
                ParamUnit::Db => OXI_DB,
                ParamUnit::Hz => OXI_HZ,
                ParamUnit::Semitones => OXI_SEMITONES,
                ParamUnit::Seconds => OXI_SECONDS,
                ParamUnit::Beats => OXI_BEATS,
                ParamUnit::Enum => OXI_ENUM,
            },
            min: self.min,
            max: self.max,
            default_value: self.default_value,
            smoothing: match self.smoothing {
                Smoothing::None => OXI_SMOOTH_NONE,
                Smoothing::Linear => OXI_SMOOTH_LINEAR,
                Smoothing::OnePole => OXI_SMOOTH_ONE_POLE,
            },
            rate: match self.rate {
                ParamRate::Control => OXI_CONTROL_RATE,
                ParamRate::Audio => OXI_AUDIO_RATE,
            },
            automation: if self.automatable { 1 } else { 0 },
            mapping: match self.mapping {
                ParamMapping::Default => OXI_MAP_DEFAULT,
                ParamMapping::Linear => OXI_MAP_LINEAR,
                ParamMapping::Log => OXI_MAP_LOG,
                ParamMapping::Bipolar => OXI_MAP_BIPOLAR,
                ParamMapping::Enum => OXI_MAP_ENUM,
            },
        }
    }
}
