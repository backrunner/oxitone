//! Parameter specification table for `oxitone.noise@1.0.0`.
//! Indices match the descriptor order; instances keep a dense value table.

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterSpec, ParameterUnit};
use oxitone_graph::descriptor::{PluginCapabilities, PluginDescriptor, PluginKind};
use oxitone_graph::ChannelLayout;

use crate::params::{bipolar, enum_spec, seconds, smoothed, spec, stepped_continuous};

pub const COLOR: usize = 0;
pub const DENSITY: usize = 1;
pub const WIDTH: usize = 2;
pub const SEED: usize = 3;
pub const FILTER_TYPE: usize = 4;
pub const FILTER_CUTOFF: usize = 5;
pub const FILTER_RESONANCE: usize = 6;
pub const FILTER_KEY_TRACK: usize = 7;
pub const FILTER_ENV_ATTACK: usize = 8;
pub const FILTER_ENV_DECAY: usize = 9;
pub const FILTER_ENV_SUSTAIN: usize = 10;
pub const FILTER_ENV_RELEASE: usize = 11;
pub const FILTER_ENV_AMOUNT: usize = 12;
pub const LFO_SHAPE: usize = 13;
pub const LFO_RATE: usize = 14;
pub const LFO_PHASE: usize = 15;
pub const LFO_CUTOFF: usize = 16;
pub const LFO_LEVEL: usize = 17;
pub const LFO_PAN: usize = 18;
pub const AMP_ATTACK: usize = 19;
pub const AMP_DECAY: usize = 20;
pub const AMP_SUSTAIN: usize = 21;
pub const AMP_RELEASE: usize = 22;
pub const VOICE_MODE: usize = 23;
pub const GLIDE: usize = 24;
pub const VELOCITY_SENSITIVITY: usize = 25;
pub const LEVEL: usize = 26;
pub const PAN: usize = 27;
pub const LOW_CUT: usize = 28;
pub const SWEEP_ENABLED: usize = 29;
pub const SWEEP_TO: usize = 30;
pub const SWEEP_BEATS: usize = 31;
pub const SWEEP_CURVE: usize = 32;
pub const SWEEP_FADE: usize = 33;
pub const DRIFT_RATE: usize = 34;
pub const DRIFT_CUTOFF: usize = 35;
pub const DRIFT_LEVEL: usize = 36;
pub const DRIFT_PAN: usize = 37;
pub const COUNT: usize = 38;

pub const MODE_POLY: usize = 0;
pub const MODE_MONO: usize = 1;
pub const MODE_LEGATO: usize = 2;

pub fn parameters() -> Vec<ParameterSpec> {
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
        enum_spec("color", "Noise Color", 0.0, 5.0, 0.0),
        smoothed("density", "Density", 0.0, 1.0, 1.0),
        smoothed("width", "Stereo Width", 0.0, 1.0, 1.0),
        stepped_continuous("seed", "Seed", 0.0, 9999.0, 1.0),
        enum_spec("filter.type", "Filter Mode", 0.0, 3.0, 0.0),
        spec(
            "filter.cutoff",
            "Cutoff",
            ParameterUnit::Hz,
            20.0,
            20_000.0,
            20_000.0,
            ParameterSmoothing::OnePole,
            ParameterMapping::Log,
        ),
        smoothed("filter.resonance", "Resonance", 0.0, 1.0, 0.0),
        bipolar("filter.keyTrack", "Key Track", 0.0),
        seconds("filterEnv.attack", "Filter Attack", 0.005),
        seconds("filterEnv.decay", "Filter Decay", 0.3),
        stepped_continuous("filterEnv.sustain", "Filter Sustain", 0.0, 1.0, 0.0),
        seconds("filterEnv.release", "Filter Release", 0.25),
        semis("filterEnv.amount", "Env → Cutoff", 72.0),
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
        semis("lfo.cutoff", "LFO → Cutoff", 48.0),
        bipolar("lfo.level", "LFO → Level", 0.0),
        bipolar("lfo.pan", "LFO → Pan", 0.0),
        seconds("amp.attack", "Amp Attack", 0.005),
        seconds("amp.decay", "Amp Decay", 0.2),
        stepped_continuous("amp.sustain", "Amp Sustain", 0.0, 1.0, 1.0),
        seconds("amp.release", "Amp Release", 0.15),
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
        smoothed("level", "Level", 0.0, 2.0, 0.8),
        bipolar("pan", "Pan", 0.0),
        spec(
            "filter.lowCutHz",
            "Low Cut",
            ParameterUnit::Hz,
            0.,
            2000.,
            0.,
            ParameterSmoothing::OnePole,
            ParameterMapping::Linear,
        ),
        enum_spec("sweep.enabled", "Sweep", 0., 1., 0.),
        spec(
            "sweep.toHz",
            "Sweep Target",
            ParameterUnit::Hz,
            20.,
            20_000.,
            12_000.,
            ParameterSmoothing::None,
            ParameterMapping::Log,
        ),
        spec(
            "sweep.beats",
            "Sweep Length",
            ParameterUnit::Beats,
            0.0625,
            64.,
            4.,
            ParameterSmoothing::None,
            ParameterMapping::Log,
        ),
        spec(
            "sweep.curve",
            "Sweep Curve",
            ParameterUnit::Normalized,
            -1.,
            1.,
            0.,
            ParameterSmoothing::None,
            ParameterMapping::Bipolar,
        ),
        spec(
            "sweep.fade",
            "Sweep Fade",
            ParameterUnit::Normalized,
            -1.,
            1.,
            0.,
            ParameterSmoothing::None,
            ParameterMapping::Bipolar,
        ),
        spec(
            "drift.rateHz",
            "Drift Rate",
            ParameterUnit::Hz,
            0.01,
            4.,
            0.25,
            ParameterSmoothing::None,
            ParameterMapping::Log,
        ),
        spec(
            "drift.cutoff",
            "Drift → Cutoff",
            ParameterUnit::Semitones,
            0.,
            48.,
            0.,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        stepped_continuous("drift.level", "Drift → Level", 0., 1., 0.),
        stepped_continuous("drift.pan", "Drift → Pan", 0., 1., 0.),
    ];
    assert_eq!(params.len(), COUNT);
    params
}

pub fn descriptor() -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: crate::NOISE_PLUGIN_ID.into(),
        plugin_version: crate::BUILTIN_PLUGIN_VERSION.into(),
        kind: PluginKind::Instrument,
        input_layout: ChannelLayout::None,
        output_layout: ChannelLayout::Stereo,
        parameters: parameters(),
        capabilities: PluginCapabilities {
            sidechain_input: false,
            reports_tail: true,
            initial_params_in_create: true,
            transport_aware: true,
            ..Default::default()
        },
        resources: Vec::new(),
        state_schema: None,
        max_polyphony: Some(32),
    }
}
