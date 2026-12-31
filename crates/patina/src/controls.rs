//! Parameter descriptors, validation, and per-sample linear smoothing for `oxitone.patina`.

use std::ffi::CStr;

use oxitone_plugin::{
    ChannelLayout, ParamMapping, ParamRate, ParamSpec, ParamUnit, PluginFault, PluginMeta,
    Smoothing,
};

pub(crate) const PARAM_COUNT: usize = 27;

pub(crate) const META: PluginMeta = PluginMeta::effect(
    c"oxitone.patina",
    include!(concat!(env!("OUT_DIR"), "/version.rs")),
    ChannelLayout::Stereo,
    ChannelLayout::Stereo,
)
.min_host_version(c"0.1.2")
.initial_params_in_create(true)
.reports_tail(true)
.params(SPECS);

const fn norm(id: &'static CStr, label: &'static CStr, default: f64) -> ParamSpec {
    ParamSpec::new(id, label, 0.0, 1.0, default)
        .unit(ParamUnit::Normalized)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear)
}

const fn bipolar(id: &'static CStr, label: &'static CStr, default: f64) -> ParamSpec {
    ParamSpec::new(id, label, -1.0, 1.0, default)
        .unit(ParamUnit::Normalized)
        .mapping(ParamMapping::Bipolar)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear)
}

const fn db(
    id: &'static CStr,
    label: &'static CStr,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(id, label, min, max, default)
        .unit(ParamUnit::Db)
        .mapping(if min < 0.0 && max > 0.0 {
            ParamMapping::Bipolar
        } else {
            ParamMapping::Linear
        })
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear)
}

const fn hz(
    id: &'static CStr,
    label: &'static CStr,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(id, label, min, max, default)
        .unit(ParamUnit::Hz)
        .mapping(ParamMapping::Log)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear)
}

const fn choice(id: &'static CStr, label: &'static CStr, max: f64, default: f64) -> ParamSpec {
    ParamSpec::new(id, label, 0.0, max, default)
        .unit(ParamUnit::Enum)
        .mapping(ParamMapping::Enum)
}

pub(crate) const IDX_INPUT_DB: usize = 0;
pub(crate) const IDX_DRIVE_MODE: usize = 1;
pub(crate) const IDX_DRIVE_DB: usize = 2;
pub(crate) const IDX_DRIVE_BIAS: usize = 3;
pub(crate) const IDX_DRIVE_COLOR: usize = 4;
pub(crate) const IDX_DRIVE_MIX: usize = 5;
pub(crate) const IDX_DIGITAL_MODE: usize = 6;
pub(crate) const IDX_BITS: usize = 7;
pub(crate) const IDX_RATE_HZ: usize = 8;
pub(crate) const IDX_JITTER: usize = 9;
pub(crate) const IDX_DIGITAL_MIX: usize = 10;
pub(crate) const IDX_WOW: usize = 11;
pub(crate) const IDX_FLUTTER: usize = 12;
pub(crate) const IDX_DRIFT_RATE: usize = 13;
pub(crate) const IDX_DROPOUT: usize = 14;
pub(crate) const IDX_TIMBRE_PROFILE: usize = 15;
pub(crate) const IDX_TIMBRE_AMOUNT: usize = 16;
pub(crate) const IDX_LOW_CUT_HZ: usize = 17;
pub(crate) const IDX_HIGH_CUT_HZ: usize = 18;
pub(crate) const IDX_TIMBRE_RESONANCE: usize = 19;
pub(crate) const IDX_NOISE_TYPE: usize = 20;
pub(crate) const IDX_NOISE_LEVEL: usize = 21;
pub(crate) const IDX_NOISE_FOLLOW: usize = 22;
pub(crate) const IDX_NOISE_TONE: usize = 23;
pub(crate) const IDX_MONO_LOW_HZ: usize = 24;
pub(crate) const IDX_WIDTH: usize = 25;
pub(crate) const IDX_OUTPUT_DB: usize = 26;

pub(crate) const SPECS: &[ParamSpec; PARAM_COUNT] = &[
    db(c"inputDb", c"Input", -24.0, 24.0, 0.0),
    choice(c"driveMode", c"Circuit", 3.0, 0.0),
    db(c"driveDb", c"Drive", 0.0, 24.0, 6.0),
    bipolar(c"driveBias", c"Bias", 0.15),
    bipolar(c"driveColor", c"Color", 0.0),
    norm(c"driveMix", c"Drive Mix", 0.65),
    choice(c"digitalMode", c"Quantizer", 2.0, 0.0),
    ParamSpec::new(c"bits", c"Bits", 2.0, 24.0, 16.0)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear),
    hz(c"rateHz", c"Clock Rate", 400.0, 48000.0, 32000.0),
    norm(c"jitter", c"Clock Jitter", 0.0),
    norm(c"digitalMix", c"Digital Mix", 0.0),
    norm(c"wow", c"Wow", 0.12),
    norm(c"flutter", c"Flutter", 0.06),
    ParamSpec::new(c"driftRate", c"Drift Speed", 0.25, 2.5, 1.0)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear),
    norm(c"dropout", c"Dropouts", 0.0),
    choice(c"timbreProfile", c"Medium", 6.0, 0.0),
    norm(c"timbreAmount", c"Character", 0.5),
    hz(c"lowCutHz", c"Low Cut", 20.0, 2000.0, 30.0),
    hz(c"highCutHz", c"High Cut", 800.0, 20000.0, 16500.0),
    norm(c"timbreResonance", c"Resonance", 0.15),
    choice(c"noiseType", c"Texture", 3.0, 0.0),
    norm(c"noiseLevel", c"Texture Level", 0.0),
    norm(c"noiseFollow", c"Follow Input", 1.0),
    bipolar(c"noiseTone", c"Texture Tone", 0.0),
    hz(c"monoLowHz", c"Mono Bass", 20.0, 600.0, 110.0),
    ParamSpec::new(c"width", c"Stereo Width", 0.0, 2.0, 1.0)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear),
    db(c"outputDb", c"Output", -24.0, 24.0, 0.0),
];

#[derive(Clone)]
pub(crate) struct Controls {
    pub current: [f64; PARAM_COUNT],
    pub target: [f64; PARAM_COUNT],
    ramp: [u32; PARAM_COUNT],
    active_mask: u32,
    ramp_frames: u32,
}

impl Default for Controls {
    fn default() -> Self {
        let mut values = [0.0; PARAM_COUNT];
        for (slot, spec) in values.iter_mut().zip(SPECS.iter()) {
            *slot = spec.default_value();
        }
        Self {
            current: values,
            target: values,
            ramp: [0; PARAM_COUNT],
            active_mask: 0,
            ramp_frames: 384,
        }
    }
}

impl Controls {
    pub fn set_rate(&mut self, sample_rate: f64) {
        self.ramp_frames = (sample_rate * 0.008).round().max(1.0) as u32;
    }

    pub fn set_initial(&mut self, index: u32, value: f64) -> Result<(), PluginFault> {
        let idx = index as usize;
        let spec = SPECS.get(idx).ok_or(PluginFault)?;
        if !value.is_finite() {
            return Err(PluginFault);
        }
        let clamped = value.clamp(spec.min(), spec.max());
        let v = if spec.unit_kind() == ParamUnit::Enum {
            clamped.round()
        } else {
            clamped
        };
        self.current[idx] = v;
        self.target[idx] = v;
        self.ramp[idx] = 0;
        self.active_mask &= !(1u32 << idx);
        Ok(())
    }

    pub fn set_live(&mut self, index: u32, value: f64) -> Result<(), PluginFault> {
        let idx = index as usize;
        let spec = SPECS.get(idx).ok_or(PluginFault)?;
        if !value.is_finite() {
            return Err(PluginFault);
        }
        let clamped = value.clamp(spec.min(), spec.max());
        if spec.unit_kind() == ParamUnit::Enum {
            let v = clamped.round();
            self.current[idx] = v;
            self.target[idx] = v;
            self.ramp[idx] = 0;
            self.active_mask &= !(1u32 << idx);
        } else if (clamped - self.target[idx]).abs() > 1e-12 {
            self.target[idx] = clamped;
            self.ramp[idx] = self.ramp_frames;
            self.active_mask |= 1u32 << idx;
        }
        Ok(())
    }

    pub fn snap_to_targets(&mut self) {
        self.current = self.target;
        self.ramp = [0; PARAM_COUNT];
        self.active_mask = 0;
    }

    #[inline]
    pub fn step(&mut self) -> bool {
        if self.active_mask == 0 {
            return false;
        }
        let mut mask = self.active_mask;
        while mask != 0 {
            let idx = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let rem = self.ramp[idx];
            if rem <= 1 {
                self.current[idx] = self.target[idx];
                self.ramp[idx] = 0;
                self.active_mask &= !(1u32 << idx);
            } else {
                self.current[idx] += (self.target[idx] - self.current[idx]) / f64::from(rem);
                self.ramp[idx] = rem - 1;
            }
        }
        true
    }
}
