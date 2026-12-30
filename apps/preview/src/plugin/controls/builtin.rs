//! Musical labels and explicit enum choices, independent of DSP descriptor diagnostics.
use crate::plugin::layout::model::{Choice, Control};
use oxitone_core::wire::ParameterUnit;
use oxitone_graph::PluginDescriptor;

pub fn choice_labels(plugin_id: &str, id: &str) -> &'static [&'static str] {
    match (plugin_id, id) {
        ("oxitone.filter", "mode") => &["Low pass", "High pass", "Band pass", "Notch", "All pass"],
        ("oxitone.filter", "slope") => &["12 dB/oct", "24 dB/oct"],
        ("oxitone.nonlinear-filter", "mode") => &["Low pass", "High pass", "Band pass", "Notch"],
        ("oxitone.distortion", "mode") => &["Soft", "Hard", "Fold", "Asymmetric"],
        ("oxitone.clipper", "mode") => &["Hard", "Soft"],
        ("oxitone.saturator", "curve") => &["Tanh", "Cubic"],
        ("oxitone.saturator", "oversample") => &["2×", "4×"],
        ("oxitone.compressor", "detector") => &["Peak", "RMS"],
        ("oxitone.compressor" | "oxitone.limiter", "lfoShape") => {
            &["Pump", "Sine", "Triangle", "Square"]
        }
        ("oxitone.phaser", "stages") => &["4 stages", "8 stages"],
        ("oxitone.balance", "channelMode") => {
            &["Stereo", "Swap L/R", "Left only", "Right only", "Side only"]
        }
        ("oxitone.de-esser", "mode") => &["Split band", "Wideband"],
        ("oxitone.auto-pan", "shape") => &["Sine", "Triangle", "Ramp", "Square"],
        ("oxitone.tape", "speed") => &["15 ips", "30 ips"],
        ("oxitone.chorus", "voices") => &["Dual", "Ensemble"],
        ("oxitone.bitcrush", "mode") => &["Round", "Fold"],
        ("oxitone.gate", "flip") => &["Gate", "Duck"],
        ("oxitone.pitch-shifter", "mode") => &["Pitch", "Tune Hz", "Shift Hz"],
        ("oxitone.spectral-balancer", "profile") => &["Neutral", "Warm", "Bright"],
        ("oxitone.spectral-balancer", "mode") => &["Tame peaks", "Balance"],
        ("oxitone.warmth", "character") => &["Triode", "Transformer", "Velvet"],
        ("oxitone.sampler" | "oxitone.multisampler", "loop") => &["Off", "Forward"],
        (_, "polarity") => &["Normal", "Inverted"],
        (_, "bypass") => &["Enabled", "Bypassed"],
        _ => crate::visualizer::choice_labels(plugin_id, id),
    }
}

pub fn control(descriptor: &PluginDescriptor, id: &str) -> Control {
    let spec = descriptor
        .parameters
        .iter()
        .find(|p| p.id == id)
        .expect("bundled panel binding must exist in its descriptor");
    let label = match id {
        "detector" if descriptor.plugin_id == "oxitone.compressor" => "Mode",
        "profile" if descriptor.plugin_id == "oxitone.spectral-balancer" => "Profile",
        "timeBeats" => "Tempo time",
        "timeSeconds" => "Free time",
        "rateBeats" => "Tempo rate",
        "rateSeconds" => "Free rate",
        "rootKey" => "Root note",
        "velocitySensitivity" => "Velocity",
        "detectorHz" => "Detector HP",
        "punch" => "Soft / Punch",
        "targetLufs" => "Target",
        "shiftHz" => "Shift",
        "semitones" => "Coarse",
        "sourceHz" => "Source",
        "targetHz" => "Target",
        "sidechainHighpassHz" => "High pass",
        "sidechainGainDb" => "Sidechain gain",
        "lfoDepth" => "Depth",
        "lfoPhase" => "Phase",
        "lfoShape" => "Shape",
        "upwardDb" => "Upward gain",
        "downwardRatio" => "Ratio",
        "upperThresholdDb" => "Upper",
        "lowerThresholdDb" => "Lower",
        "feedbackFilterHz" => "Low pass",
        "saturation" => "Saturation",
        "hfComp" => "HF comp",
        "stereoOffset" => "R offset",
        "ducking" => "Ducking",
        "headBumpDb" => "Bump gain",
        "headBumpHz" => "Bump freq",
        "highpassHz" => "High pass",
        "lowpassHz" => "Low pass",
        "lowHz" => "Low split",
        "highHz" => "High split",
        "color" if descriptor.plugin_id == "oxitone.exciter" => "Color",
        "amp.attack" => "Attack",
        "amp.decay" => "Decay",
        "amp.sustain" => "Sustain",
        "amp.release" => "Release",
        id if id.starts_with("band") && id.ends_with("freqHz") => "Frequency",
        id if id.starts_with("band") && id.ends_with("gainDb") => "Gain",
        id if id.starts_with("band") && id.ends_with("dynDb") => "Dynamic",
        id if id.starts_with("band") && id.ends_with("thresholdDb") => "Threshold",
        id if id.starts_with("band") && id.ends_with(".q") => "Q",
        _ => spec.label.split(" (").next().unwrap_or(&spec.label),
    };
    let labels = choice_labels(descriptor.plugin_id.as_str(), id);
    if !labels.is_empty() {
        return Control::Choice {
            parameter: id.into(),
            label: Some(label.into()),
            options: labels
                .iter()
                .enumerate()
                .map(|(i, label)| Choice {
                    value: i as f64,
                    label: (*label).into(),
                })
                .collect(),
        };
    }
    if id == "tempoFactor" {
        Control::Readout {
            parameter: id.into(),
            label: Some(label.into()),
        }
    } else if spec.unit == ParameterUnit::Enum && spec.min == 0. && spec.max == 1. {
        Control::Toggle {
            parameter: id.into(),
            label: Some(label.into()),
        }
    } else {
        Control::Knob {
            parameter: id.into(),
            label: Some(label.into()),
        }
    }
}

pub fn sampler_pages(
    descriptor: &PluginDescriptor,
) -> Option<Vec<crate::plugin::layout::model::Page>> {
    if descriptor.plugin_version != "1.0.0" {
        return None;
    }
    let groups: &[(&str, &[&str])] = match descriptor.plugin_id.as_str() {
        "oxitone.sampler" => &[
            ("Playback", &["loop", "rootKey", "start"]),
            (
                "Amplitude",
                &["amp.attack", "amp.decay", "amp.sustain", "amp.release"],
            ),
            ("Output", &["velocitySensitivity", "level", "pan"]),
        ],
        "oxitone.multisampler" => &[
            ("Playback", &["transpose", "start", "loop"]),
            (
                "Amplitude",
                &["amp.attack", "amp.decay", "amp.sustain", "amp.release"],
            ),
            ("Output", &["velocitySensitivity", "level", "pan"]),
        ],
        "oxitone.slicer" => &[("Playback", &["level", "pan", "tempoFactor"])],
        _ => return None,
    };
    Some(vec![crate::plugin::layout::model::Page {
        id: "main".into(),
        title: "Instrument".into(),
        groups: groups
            .iter()
            .enumerate()
            .map(|(i, (title, ids))| crate::plugin::layout::model::Group {
                id: format!("group-{i}"),
                title: (*title).into(),
                columns: ids.len() as u32,
                controls: ids.iter().map(|id| control(descriptor, id)).collect(),
            })
            .collect(),
    }])
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/controls/builtin.rs"]
mod tests;
