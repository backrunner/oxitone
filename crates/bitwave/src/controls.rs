use std::ffi::CStr;

use oxitone_plugin::{
    ChannelLayout, ParamMapping, ParamRate, ParamSpec, ParamUnit, PluginFault, PluginMeta,
    Smoothing,
};

pub(crate) const VOICES: usize = 8;
pub(crate) const META: PluginMeta = PluginMeta::instrument(
    c"oxitone.bitwave",
    include!(concat!(env!("OUT_DIR"), "/version.rs")),
    ChannelLayout::Stereo,
)
.min_host_version(c"0.1.2")
.max_polyphony(VOICES as u32)
.initial_params_in_create(true)
.reports_tail(true)
.params(SPECS);

const fn level(id: &'static CStr, label: &'static CStr, default: f64) -> ParamSpec {
    ParamSpec::new(id, label, 0.0, 1.0, default)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::Linear)
}

const fn choice(id: &'static CStr, label: &'static CStr, max: f64, default: f64) -> ParamSpec {
    ParamSpec::new(id, label, 0.0, max, default)
        .unit(ParamUnit::Enum)
        .mapping(ParamMapping::Enum)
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
}

// Declare each field alongside its ABI slot so reordering can't silently retarget automation.
macro_rules! controls {
    ($($field:ident: $spec:expr),+ $(,)?) => {
        const SPECS: &[ParamSpec] = &[$($spec),+];

        #[derive(Clone, Copy)]
        pub(crate) struct Controls {
            $(pub $field: f64),+
        }

        impl Default for Controls {
            fn default() -> Self {
                Self { $($field: ($spec).default_value()),+ }
            }
        }

        impl Controls {
            pub fn set(&mut self, index: u32, value: f64) -> Result<(), PluginFault> {
                let index = index as usize;
                let spec = SPECS.get(index).ok_or(PluginFault)?;
                if !value.is_finite() {
                    return Err(PluginFault);
                }
                let value = value.clamp(spec.min(), spec.max());
                let fields = [$(&mut self.$field),+];
                *fields[index] = if spec.unit_kind() == ParamUnit::Enum { value.round() } else { value };
                Ok(())
            }
        }
    };
}

controls! {
    pulse_a: level(c"pulseA", c"Pulse A", 0.78),
    pulse_b: level(c"pulseB", c"Pulse B", 0.22),
    triangle: level(c"triangle", c"Triangle", 0.18),
    noise: level(c"noise", c"Noise", 0.0),
    duty_a: choice(c"dutyA", c"Duty A", 3.0, 1.0),
    duty_b: choice(c"dutyB", c"Duty B", 3.0, 2.0),
    interval: ParamSpec::new(c"interval", c"B Tune", -24.0, 24.0, 12.0)
        .unit(ParamUnit::Semitones).mapping(ParamMapping::Bipolar),
    octave: choice(c"octave", c"Tri Octave", 2.0, 0.0),
    noise_mode: choice(c"noiseMode", c"Sequence", 1.0, 0.0),
    noise_hz: hz(c"noiseHz", c"Noise Clock", 80.0, 24000.0, 16000.0),
    noise_decay: ParamSpec::new(c"noiseDecay", c"Fade (0 holds)", 0.0, 1.0, 0.0).unit(ParamUnit::Seconds),
    attack: ParamSpec::new(c"attack", c"Attack", 0.0, 1.0, 0.002).unit(ParamUnit::Seconds),
    decay: ParamSpec::new(c"decay", c"Decay", 0.001, 2.0, 0.14).unit(ParamUnit::Seconds).mapping(ParamMapping::Log),
    sustain: ParamSpec::new(c"sustain", c"Sustain", 0.0, 1.0, 0.68),
    release: ParamSpec::new(c"release", c"Release", 0.002, 2.0, 0.045).unit(ParamUnit::Seconds).mapping(ParamMapping::Log),
    sweep: ParamSpec::new(c"sweep", c"Start Pitch", -36.0, 36.0, 0.0)
        .unit(ParamUnit::Semitones).mapping(ParamMapping::Bipolar),
    sweep_time: ParamSpec::new(c"sweepTime", c"Glide", 0.001, 1.0, 0.08).unit(ParamUnit::Seconds).mapping(ParamMapping::Log),
    vibrato: ParamSpec::new(c"vibrato", c"Vibrato", 0.0, 1.0, 0.12).unit(ParamUnit::Semitones),
    vibrato_rate: hz(c"vibratoRate", c"Vibrato Rate", 1.0, 14.0, 5.8),
    clock: choice(c"clock", c"Pitch Update", 1.0, 0.0),
    arp: choice(c"arp", c"Chord", 5.0, 0.0),
    arp_rate: hz(c"arpRate", c"Steps per second", 1.0, 60.0, 18.0),
    width: level(c"width", c"Stereo Spread", 0.12),
    volume: level(c"volume", c"Output", 0.78),
    warmth: level(c"warmth", c"Warmth", 0.0),
    drive_db: ParamSpec::new(c"driveDb", c"Drive", 0.0, 18.0, 8.0)
        .unit(ParamUnit::Db).smoothing(Smoothing::Linear),
    tone_hz: hz(c"toneHz", c"Tone", 600.0, 20000.0, 5600.0).smoothing(Smoothing::Linear),
    crush: level(c"crush", c"Crush", 0.0),
    bits: ParamSpec::new(c"bits", c"Bits", 3.0, 12.0, 6.0)
        .unit(ParamUnit::Enum).mapping(ParamMapping::Enum),
    crush_hz: hz(c"crushHz", c"Clock", 1000.0, 48000.0, 9600.0).smoothing(Smoothing::Linear),
}

pub(crate) const LEVELS: usize = 11;

impl Controls {
    pub fn levels(&self, rate: f64) -> [f64; LEVELS] {
        [
            self.pulse_a,
            self.pulse_b,
            self.triangle,
            self.noise,
            self.width,
            self.volume,
            self.warmth,
            1.7 * 10.0_f64.powf(self.drive_db / 20.0),
            1.0 - (-std::f64::consts::TAU * self.tone_hz / rate).exp(),
            self.crush,
            self.crush_hz.min(rate / crate::FACTOR as f64),
        ]
    }
}
