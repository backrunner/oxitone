//! Synth modules follow the sound path; modulation and matrix have separate pages.
use crate::plugin::layout::model::{Choice, Control, Group, Page};
mod matrix;
mod oscillator;
pub(crate) mod visibility;

fn knob(id: &str, label: &str) -> Control {
    Control::Knob {
        parameter: id.into(),
        label: Some(label.into()),
    }
}
fn choice(id: &str, label: &str, names: &[&str]) -> Control {
    Control::Choice {
        parameter: id.into(),
        label: Some(label.into()),
        options: names
            .iter()
            .enumerate()
            .map(|(i, n)| Choice {
                value: i as f64,
                label: (*n).into(),
            })
            .collect(),
    }
}
fn group(id: &str, title: &str, columns: u32, controls: Vec<Control>) -> Group {
    Group {
        id: id.into(),
        title: title.into(),
        columns,
        controls,
    }
}
pub fn pages() -> Vec<Page> {
    vec![
        Page {
            id: "sound".into(),
            title: "Oscillators".into(),
            groups: vec![
                oscillator::group("oscA", "Oscillator A"),
                oscillator::group("oscB", "Oscillator B"),
                oscillator::group("oscC", "Oscillator C"),
            ],
        },
        shaping(),
        modulation(),
        Page {
            id: "curves".into(),
            title: "Curves".into(),
            groups: vec![curve("lfo3", "LFO 3"), curve("lfo4", "LFO 4")],
        },
        matrix::page(),
    ]
}

fn shaping() -> Page {
    Page {
        id: "shaping".into(),
        title: "Tone".into(),
        groups: vec![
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
                    knob("filterEnv.amount", "Envelope depth"),
                ],
            ),
            group(
                "filter2",
                "Filter 2",
                3,
                vec![
                    choice(
                        "filter2.routing",
                        "Route",
                        &["Off", "Serial", "Parallel", "Split"],
                    ),
                    choice(
                        "filter2.type",
                        "Mode",
                        &["Low pass", "High pass", "Band pass"],
                    ),
                    Control::FilterResponse {
                        label: None,
                        mode: "filter2.type".into(),
                        cutoff: "filter2.cutoff".into(),
                        resonance: "filter2.resonance".into(),
                    },
                    knob("filter2.cutoff", "Cutoff"),
                    knob("filter2.resonance", "Resonance"),
                    knob("filter2.mix", "Mix"),
                ],
            ),
            group(
                "sub",
                "Sub & noise",
                3,
                vec![
                    Control::SubOscillator {
                        label: None,
                        wave: "sub.wave".into(),
                        octave: "sub.octave".into(),
                        level: "sub.level".into(),
                    },
                    choice(
                        "sub.wave",
                        "Wave",
                        &["Sine", "Triangle", "Saw", "Square", "Pulse", "Rounded"],
                    ),
                    knob("sub.octave", "Octave"),
                    knob("sub.level", "Sub level"),
                    knob("noise.level", "Noise level"),
                ],
            ),
            group(
                "mix",
                "Oscillator mix",
                3,
                vec![
                    knob("osc.mix", "A / B"),
                    knob("fm", "FM from B"),
                    knob("ring", "Ring modulation"),
                ],
            ),
            group(
                "voice",
                "Voice & output",
                3,
                vec![
                    choice("voiceMode", "Voicing", &["Poly", "Mono", "Legato"]),
                    knob("glide", "Glide"),
                    knob("level", "Volume"),
                    knob("pan", "Pan"),
                ],
            ),
        ],
    }
}

fn modulation() -> Page {
    Page {
        id: "modulation".into(),
        title: "Modulation".into(),
        groups: vec![
            envelope("amp", "Amplitude envelope"),
            envelope("filterEnv", "Filter envelope"),
            envelope("modEnv", "Modulation envelope"),
            lfo("lfo", "LFO 1"),
            lfo("lfo2", "LFO 2"),
            group(
                "macros",
                "Macros",
                4,
                (1..=4)
                    .map(|i| knob(&format!("macro{i}"), &format!("Macro {i}")))
                    .collect(),
            ),
            group(
                "depths",
                "LFO 1 destinations",
                3,
                vec![
                    knob("lfo.cutoff", "Filter"),
                    knob("lfo.pitch", "Pitch"),
                    knob("lfo.level", "Amplitude"),
                    knob("lfo.positionA", "A position"),
                    knob("lfo.positionB", "B position"),
                ],
            ),
        ],
    }
}
fn curve(id: &str, title: &str) -> Group {
    let mut controls = vec![
        choice(&format!("{id}.mode"), "Playback", &["Loop", "One shot"]),
        choice(
            &format!("{id}.interpolation"),
            "Curve",
            &["Smooth", "Linear"],
        ),
        knob(&format!("{id}.beats"), "Beats"),
        knob(&format!("{id}.count"), "Points"),
    ];
    controls.extend((1..=16).map(|i| knob(&format!("{id}.point{i}"), &format!("Point {i}"))));
    group(id, title, 4, controls)
}
fn lfo(id: &str, title: &str) -> Group {
    group(
        id,
        title,
        2,
        vec![
            Control::LfoCurve {
                label: None,
                shape: format!("{id}.shape"),
                rate: format!("{id}.rateHz"),
                phase: format!("{id}.phase"),
            },
            choice(
                &format!("{id}.shape"),
                "Shape",
                &["Sine", "Triangle", "Ramp", "Square"],
            ),
            knob(&format!("{id}.rateHz"), "Rate"),
            knob(&format!("{id}.phase"), "Phase"),
        ],
    )
}
fn envelope(id: &str, title: &str) -> Group {
    group(
        id,
        title,
        4,
        vec![
            Control::Envelope {
                label: None,
                attack: format!("{id}.attack"),
                decay: format!("{id}.decay"),
                sustain: format!("{id}.sustain"),
                release: format!("{id}.release"),
            },
            knob(&format!("{id}.attack"), "Attack"),
            knob(&format!("{id}.decay"), "Decay"),
            knob(&format!("{id}.sustain"), "Sustain"),
            knob(&format!("{id}.release"), "Release"),
            knob(&format!("{id}.attackCurve"), "Attack curve"),
            knob(&format!("{id}.decayCurve"), "Decay curve"),
            knob(&format!("{id}.releaseCurve"), "Release curve"),
        ],
    )
}
