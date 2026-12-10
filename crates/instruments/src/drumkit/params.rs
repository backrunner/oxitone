//! Parameter specification table for `oxitone.drumkit@1.0.0`.
//! Indices match descriptor order; instances keep a dense value table.

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterSpec, ParameterUnit};
use oxitone_graph::descriptor::{PluginCapabilities, PluginDescriptor, PluginKind};
use oxitone_graph::ChannelLayout;

use crate::params::{bipolar, enum_spec, smoothed, spec, stepped_continuous};

pub const PLAY_MODE: usize = 0;
pub const TRANSPOSE: usize = 1;
pub const DECAY: usize = 2;
pub const ATTACK: usize = 3;
pub const TONE: usize = 4;
pub const VELOCITY_SENSITIVITY: usize = 5;
pub const LEVEL: usize = 6;
pub const PAN: usize = 7;
pub const KICK_LEVEL: usize = 8;
pub const KICK_TUNE: usize = 9;
pub const KICK_DECAY: usize = 10;
pub const SNARE_LEVEL: usize = 11;
pub const SNARE_TUNE: usize = 12;
pub const SNARE_DECAY: usize = 13;
pub const HAT_LEVEL: usize = 14;
pub const HAT_TUNE: usize = 15;
pub const HAT_DECAY: usize = 16;
pub const TOM_LEVEL: usize = 17;
pub const TOM_TUNE: usize = 18;
pub const CYMBAL_LEVEL: usize = 19;
pub const CYMBAL_DECAY: usize = 20;
pub const PERC_LEVEL: usize = 21;
pub const COUNT: usize = 22;

pub const PLAY_MODE_ONESHOT: usize = 0;
pub const PLAY_MODE_GATE: usize = 1;

fn tune_spec(id: &str, label: &str, range: f64) -> ParameterSpec {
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
}

pub fn parameters() -> Vec<ParameterSpec> {
    let params = vec![
        enum_spec("playMode", "Trigger Mode", 0.0, 1.0, 0.0),
        tune_spec("transpose", "Transpose", 24.0),
        stepped_continuous("decay", "Kit Decay", 0.05, 1.0, 1.0),
        spec(
            "attack",
            "Attack",
            ParameterUnit::Seconds,
            0.0,
            0.05,
            0.0005,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        bipolar("tone", "Tone Tilt", 0.0),
        stepped_continuous("velocitySensitivity", "Velocity Sensitivity", 0.0, 1.0, 0.8),
        smoothed("level", "Level", 0.0, 2.0, 1.0),
        bipolar("pan", "Pan", 0.0),
        stepped_continuous("kick.level", "Kick Level", 0.0, 2.0, 1.0),
        tune_spec("kick.tune", "Kick Tune", 12.0),
        stepped_continuous("kick.decay", "Kick Decay", 0.05, 1.0, 1.0),
        stepped_continuous("snare.level", "Snare Level", 0.0, 2.0, 1.0),
        tune_spec("snare.tune", "Snare Tune", 12.0),
        stepped_continuous("snare.decay", "Snare Decay", 0.05, 1.0, 1.0),
        stepped_continuous("hat.level", "Hat Level", 0.0, 2.0, 1.0),
        tune_spec("hat.tune", "Hat Tune", 12.0),
        stepped_continuous("hat.decay", "Hat Decay", 0.05, 1.0, 1.0),
        stepped_continuous("tom.level", "Tom Level", 0.0, 2.0, 1.0),
        tune_spec("tom.tune", "Tom Tune", 12.0),
        stepped_continuous("cymbal.level", "Cymbal Level", 0.0, 2.0, 1.0),
        stepped_continuous("cymbal.decay", "Cymbal Decay", 0.05, 1.0, 1.0),
        stepped_continuous("perc.level", "Perc Level", 0.0, 2.0, 1.0),
    ];
    assert_eq!(params.len(), COUNT);
    params
}

pub fn descriptor() -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: crate::DRUMKIT_PLUGIN_ID.into(),
        plugin_version: crate::BUILTIN_PLUGIN_VERSION.into(),
        kind: PluginKind::Instrument,
        input_layout: ChannelLayout::None,
        output_layout: ChannelLayout::Stereo,
        parameters: parameters(),
        capabilities: PluginCapabilities {
            sidechain_input: false,
            reports_tail: true,
            supports_state: true,
            supports_resources: true,
            dynamic_resources: true,
            initial_params_in_create: true,
            ..Default::default()
        },
        resources: Vec::new(),
        state_schema: Some(super::state::SCHEMA_ID),
        max_polyphony: Some(super::MAX_VOICES as u32),
    }
}
