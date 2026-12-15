use std::ffi::CStr;

use oxitone_plugin::{
    ChannelLayout, ParamMapping, ParamRate, ParamSpec, ParamUnit, PluginMeta, Smoothing,
};

const fn tone(
    id: &'static CStr,
    label: &'static CStr,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(id, label, min, max, default)
        .rate(ParamRate::Control)
        .automatable(true)
        .mapping(ParamMapping::Linear)
}

const PARAMETERS: [ParamSpec; 12] = [
    ParamSpec::new(c"volume", c"Volume", 0.0, 1.0, 0.8)
        .rate(ParamRate::Audio)
        .smoothing(Smoothing::OnePole)
        .automatable(true)
        .mapping(ParamMapping::Linear),
    ParamSpec::new(c"decay", c"Decay", 0.5, 2.0, 1.0)
        .rate(ParamRate::Control)
        .automatable(true)
        .mapping(ParamMapping::Linear),
    tone(c"kickTune", c"Kick Tune (Hz)", 32.0, 80.0, 48.0).unit(ParamUnit::Hz),
    tone(c"kickSweep", c"Kick Sweep (Hz)", 0.0, 400.0, 130.0).unit(ParamUnit::Hz),
    tone(c"kickClick", c"Kick Click", 0.0, 1.0, 0.0),
    tone(c"snareTune", c"Snare Body (Hz)", 100.0, 320.0, 185.0).unit(ParamUnit::Hz),
    tone(c"snareSnap", c"Snare Snap", 0.0, 1.0, 0.0),
    tone(c"kickDecay", c"Kick Decay", 0.25, 2.0, 1.0),
    tone(c"snareDecay", c"Snare Decay", 0.25, 2.0, 1.0),
    tone(c"closedDecay", c"Closed Hat Decay", 0.25, 2.0, 1.0),
    tone(c"openDecay", c"Open Hat Decay", 0.25, 2.0, 1.0),
    tone(c"hatTone", c"Hat Color", 0.0, 1.0, 0.0),
];

pub(crate) const META: PluginMeta =
    PluginMeta::instrument(c"example.drums", c"1.0.0", ChannelLayout::Stereo)
        .min_host_version(c"0.1.0")
        .max_polyphony(4)
        .initial_params_in_create(true)
        .reports_tail(true)
        .params(&PARAMETERS);
