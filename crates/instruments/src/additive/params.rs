//! Parameter specification table for `oxitone.additive@1.0.0`.
//! Indices match the descriptor order; instances keep a dense value table.

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterSpec, ParameterUnit};
use oxitone_graph::descriptor::{PluginCapabilities, PluginDescriptor, PluginKind};
use oxitone_graph::ChannelLayout;

use crate::params::{bipolar, enum_spec, seconds, smoothed, spec, stepped_continuous};

pub const PARTIALS: usize = 0;
pub const ROLLOFF: usize = 1;
pub const EVEN_ODD: usize = 2;
pub const FUNDAMENTAL: usize = 3;
pub const STRETCH: usize = 4;
pub const PHASE_SPREAD: usize = 5;
pub const FORMANT_CENTER: usize = 6;
pub const FORMANT_WIDTH: usize = 7;
pub const FORMANT_DEPTH: usize = 8;
pub const COMB: usize = 9;
pub const HARMONIC_DECAY: usize = 10;
pub const SHIMMER: usize = 11;
pub const SPREAD: usize = 12;
pub const MOD_ENV_ATTACK: usize = 13;
pub const MOD_ENV_DECAY: usize = 14;
pub const MOD_ENV_SUSTAIN: usize = 15;
pub const MOD_ENV_RELEASE: usize = 16;
pub const MOD_ENV_ROLLOFF: usize = 17;
pub const MOD_ENV_FORMANT: usize = 18;
pub const LFO_SHAPE: usize = 19;
pub const LFO_RATE: usize = 20;
pub const LFO_PHASE: usize = 21;
pub const LFO_PITCH: usize = 22;
pub const LFO_FORMANT: usize = 23;
pub const LFO_EVEN_ODD: usize = 24;
pub const AMP_ATTACK: usize = 25;
pub const AMP_DECAY: usize = 26;
pub const AMP_SUSTAIN: usize = 27;
pub const AMP_RELEASE: usize = 28;
pub const VOICE_MODE: usize = 29;
pub const GLIDE: usize = 30;
pub const VELOCITY_SENSITIVITY: usize = 31;
pub const LEVEL: usize = 32;
pub const PAN: usize = 33;
pub const COUNT: usize = 34;

pub const MODE_POLY: usize = 0;
pub const MODE_MONO: usize = 1;
pub const MODE_LEGATO: usize = 2;

pub fn parameters() -> Vec<ParameterSpec> {
    let signed_norm = |id: &str, label: &str, min: f64, max: f64| {
        spec(
            id,
            label,
            ParameterUnit::Normalized,
            min,
            max,
            0.0,
            ParameterSmoothing::None,
            ParameterMapping::Bipolar,
        )
    };
    let semis = |id: &str, label: &str, range: f64| {
        spec(
            id,
            label,
            ParameterUnit::Semitones,
            -range,
            range,
            0.0,
            ParameterSmoothing::None,
            ParameterMapping::Bipolar,
        )
    };
    let params = vec![
        enum_spec("partials", "Partials", 1.0, 64.0, 24.0),
        smoothed("rolloff", "Harmonic Rolloff", 0.0, 2.0, 1.0),
        bipolar("evenOdd", "Odd / Even Balance", 0.0),
        smoothed("fundamental", "Fundamental", 0.0, 2.0, 1.0),
        signed_norm("stretch", "Harmonic Stretch", -0.5, 1.0),
        stepped_continuous("phaseSpread", "Phase Dispersion", 0.0, 1.0, 0.35),
        spec(
            "formant.center",
            "Formant Freq",
            ParameterUnit::Hz,
            80.0,
            12_000.0,
            1200.0,
            ParameterSmoothing::OnePole,
            ParameterMapping::Log,
        ),
        stepped_continuous("formant.width", "Formant Width", 0.1, 1.0, 0.5),
        bipolar("formant.depth", "Formant Depth", 0.0),
        stepped_continuous("comb", "Spectral Comb", 0.0, 1.0, 0.0),
        stepped_continuous("harmonicDecay", "High Decay", 0.0, 1.0, 0.2),
        stepped_continuous("shimmer", "Partial Shimmer", 0.0, 1.0, 0.0),
        smoothed("spread", "Stereo Spread", 0.0, 1.0, 0.25),
        seconds("modEnv.attack", "Mod Attack", 0.005),
        seconds("modEnv.decay", "Mod Decay", 0.25),
        stepped_continuous("modEnv.sustain", "Mod Sustain", 0.0, 1.0, 0.0),
        seconds("modEnv.release", "Mod Release", 0.2),
        signed_norm("modEnv.rolloff", "Env → Brightness", -1.0, 1.0),
        semis("modEnv.formant", "Env → Formant", 48.0),
        enum_spec("lfo.shape", "LFO Shape", 0.0, 3.0, 0.0),
        spec(
            "lfo.rateHz",
            "LFO Rate",
            ParameterUnit::Hz,
            0.01,
            30.0,
            1.5,
            ParameterSmoothing::None,
            ParameterMapping::Log,
        ),
        stepped_continuous("lfo.phase", "LFO Phase", 0.0, 1.0, 0.0),
        semis("lfo.pitch", "LFO → Pitch", 12.0),
        semis("lfo.formant", "LFO → Formant", 36.0),
        signed_norm("lfo.evenOdd", "LFO → Odd/Even", -1.0, 1.0),
        seconds("amp.attack", "Amp Attack", 0.008),
        seconds("amp.decay", "Amp Decay", 0.2),
        stepped_continuous("amp.sustain", "Amp Sustain", 0.0, 1.0, 0.8),
        seconds("amp.release", "Amp Release", 0.25),
        enum_spec("voiceMode", "Voice Mode", 0.0, 2.0, 0.0),
        spec(
            "glide",
            "Glide",
            ParameterUnit::Seconds,
            0.0,
            2.0,
            0.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        stepped_continuous("velocitySensitivity", "Velocity", 0.0, 1.0, 0.75),
        smoothed("level", "Level", 0.0, 2.0, 1.0),
        bipolar("pan", "Pan", 0.0),
    ];
    assert_eq!(params.len(), COUNT);
    params
}

pub fn descriptor() -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: crate::ADDITIVE_PLUGIN_ID.into(),
        plugin_version: crate::BUILTIN_PLUGIN_VERSION.into(),
        kind: PluginKind::Instrument,
        input_layout: ChannelLayout::None,
        output_layout: ChannelLayout::Stereo,
        parameters: parameters(),
        capabilities: PluginCapabilities {
            sidechain_input: false,
            reports_tail: true,
            initial_params_in_create: true,
            ..Default::default()
        },
        resources: Vec::new(),
        state_schema: None,
        max_polyphony: Some(32),
    }
}
