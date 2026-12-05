//! Native panel layout for `oxitone.additive@1.0.0`.
use crate::plugin::layout::model::{choice, group, knob, Control, Page};

pub fn pages() -> Vec<Page> {
    vec![
        Page {
            id: "spectrum".into(),
            title: "Harmonics".into(),
            groups: vec![
                group(
                    "partials",
                    "Harmonic Bank",
                    3,
                    vec![
                        knob("partials", "Partials"),
                        knob("rolloff", "Rolloff"),
                        knob("evenOdd", "Odd / Even"),
                        knob("fundamental", "Fundamental"),
                        knob("stretch", "Stretch"),
                        knob("phaseSpread", "Phase Disp"),
                    ],
                ),
                group(
                    "sculpt",
                    "Formant & Timbre",
                    3,
                    vec![
                        knob("formant.center", "Formant Freq"),
                        knob("formant.width", "Width"),
                        knob("formant.depth", "Formant Depth"),
                        knob("comb", "Spectral Comb"),
                        knob("harmonicDecay", "High Decay"),
                        knob("shimmer", "Shimmer"),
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
                        knob("spread", "Stereo Spread"),
                        knob("level", "Volume"),
                        knob("pan", "Pan"),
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
                    "modEnv",
                    "Spectral Envelope",
                    4,
                    vec![
                        Control::Envelope {
                            label: None,
                            attack: "modEnv.attack".into(),
                            decay: "modEnv.decay".into(),
                            sustain: "modEnv.sustain".into(),
                            release: "modEnv.release".into(),
                        },
                        knob("modEnv.attack", "Attack"),
                        knob("modEnv.decay", "Decay"),
                        knob("modEnv.sustain", "Sustain"),
                        knob("modEnv.release", "Release"),
                        knob("modEnv.rolloff", "Env → Bright"),
                        knob("modEnv.formant", "Env → Formant"),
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
                        knob("lfo.pitch", "LFO → Pitch"),
                        knob("lfo.formant", "LFO → Formant"),
                        knob("lfo.evenOdd", "LFO → Odd/Even"),
                    ],
                ),
            ],
        },
    ]
}
