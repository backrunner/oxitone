//! Native panel layout for `oxitone.noise@1.0.0`.
use crate::plugin::layout::model::{choice, group, knob, Control, Page};

pub fn pages() -> Vec<Page> {
    vec![
        Page {
            id: "generator".into(),
            title: "Noise & Filter".into(),
            groups: vec![
                group(
                    "source",
                    "Noise Source",
                    2,
                    vec![
                        choice(
                            "color",
                            "Color",
                            &["White", "Pink", "Brown", "Blue", "Violet", "Crackle"],
                        ),
                        knob("density", "Density"),
                        knob("width", "Stereo Width"),
                        knob("seed", "Seed"),
                    ],
                ),
                group(
                    "filter",
                    "Filter",
                    3,
                    vec![
                        Control::FilterResponse {
                            label: None,
                            mode: "filter.type".into(),
                            cutoff: "filter.cutoff".into(),
                            resonance: "filter.resonance".into(),
                        },
                        choice(
                            "filter.type",
                            "Mode",
                            &["Low pass", "High pass", "Band pass", "Off"],
                        ),
                        knob("filter.cutoff", "Cutoff"),
                        knob("filter.resonance", "Resonance"),
                        knob("filter.lowCutHz", "Low Cut"),
                        knob("filter.keyTrack", "Key Track"),
                        knob("filterEnv.amount", "Env → Cutoff"),
                    ],
                ),
                group(
                    "voice",
                    "Voice & Output",
                    3,
                    vec![
                        choice("voiceMode", "Voicing", &["Poly", "Mono", "Legato"]),
                        knob("glide", "Glide"),
                        knob("velocitySensitivity", "Velocity"),
                        knob("level", "Volume"),
                        knob("pan", "Pan"),
                    ],
                ),
            ],
        },
        Page {
            id: "motion".into(),
            title: "Sweep & Drift".into(),
            groups: vec![
                group(
                    "sweep",
                    "Beat Sweep",
                    3,
                    vec![
                        Control::Toggle {
                            parameter: "sweep.enabled".into(),
                            label: Some("Sweep".into()),
                        },
                        knob("sweep.beats", "Beats"),
                        knob("sweep.curve", "Curve"),
                        knob("filter.cutoff", "Start"),
                        knob("sweep.toHz", "Target"),
                        knob("sweep.fade", "Fade"),
                    ],
                ),
                group(
                    "drift",
                    "Random Drift",
                    2,
                    vec![
                        knob("drift.rateHz", "Rate"),
                        knob("drift.cutoff", "Cutoff"),
                        knob("drift.level", "Level"),
                        knob("drift.pan", "Pan"),
                    ],
                ),
            ],
        },
        Page {
            id: "modulation".into(),
            title: "Envelopes & LFO".into(),
            groups: vec![
                group(
                    "amp",
                    "Amplitude Envelope",
                    4,
                    vec![
                        Control::Envelope {
                            label: None,
                            attack: "amp.attack".into(),
                            decay: "amp.decay".into(),
                            sustain: "amp.sustain".into(),
                            release: "amp.release".into(),
                        },
                        knob("amp.attack", "Attack"),
                        knob("amp.decay", "Decay"),
                        knob("amp.sustain", "Sustain"),
                        knob("amp.release", "Release"),
                    ],
                ),
                group(
                    "filterEnv",
                    "Filter Envelope",
                    4,
                    vec![
                        Control::Envelope {
                            label: None,
                            attack: "filterEnv.attack".into(),
                            decay: "filterEnv.decay".into(),
                            sustain: "filterEnv.sustain".into(),
                            release: "filterEnv.release".into(),
                        },
                        knob("filterEnv.attack", "Attack"),
                        knob("filterEnv.decay", "Decay"),
                        knob("filterEnv.sustain", "Sustain"),
                        knob("filterEnv.release", "Release"),
                    ],
                ),
                group(
                    "lfo",
                    "LFO Modulation",
                    3,
                    vec![
                        Control::LfoCurve {
                            label: None,
                            shape: "lfo.shape".into(),
                            rate: "lfo.rateHz".into(),
                            phase: "lfo.phase".into(),
                        },
                        choice(
                            "lfo.shape",
                            "Shape",
                            &["Sine", "Triangle", "Ramp", "Square"],
                        ),
                        knob("lfo.rateHz", "Rate"),
                        knob("lfo.phase", "Phase"),
                        knob("lfo.cutoff", "LFO → Cutoff"),
                        knob("lfo.level", "LFO → Level"),
                        knob("lfo.pan", "LFO → Pan"),
                    ],
                ),
            ],
        },
    ]
}
