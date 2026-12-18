//! Native panel layout for `oxitone.drumkit@1.0.0`.
use crate::plugin::layout::model::{choice, group, knob, Page};

pub fn pages() -> Vec<Page> {
    vec![
        Page {
            id: "kit".into(),
            title: "Kit & Core".into(),
            groups: vec![
                group(
                    "master",
                    "Kit Master",
                    3,
                    vec![
                        choice("playMode", "Trigger", &["One-shot", "Gate"]),
                        knob("transpose", "Transpose"),
                        knob("decay", "Kit Decay"),
                        knob("attack", "Attack"),
                    ],
                ),
                group(
                    "kick",
                    "Kick",
                    3,
                    vec![
                        knob("kick.level", "Level"),
                        knob("kick.tune", "Tune"),
                        knob("kick.decay", "Decay"),
                    ],
                ),
                group(
                    "snare",
                    "Snare",
                    3,
                    vec![
                        knob("snare.level", "Level"),
                        knob("snare.tune", "Tune"),
                        knob("snare.decay", "Decay"),
                    ],
                ),
                group(
                    "mix",
                    "Kit Mix",
                    4,
                    vec![
                        knob("tone", "Tone Tilt"),
                        knob("velocitySensitivity", "Velocity"),
                        knob("level", "Volume"),
                        knob("pan", "Pan"),
                    ],
                ),
            ],
        },
        Page {
            id: "tops".into(),
            title: "Hats, Toms & Cymbals".into(),
            groups: vec![
                group(
                    "hat",
                    "Hi-Hats",
                    3,
                    vec![
                        knob("hat.level", "Level"),
                        knob("hat.tune", "Tune"),
                        knob("hat.decay", "Decay"),
                    ],
                ),
                group(
                    "tom",
                    "Toms",
                    2,
                    vec![knob("tom.level", "Level"), knob("tom.tune", "Tune")],
                ),
                group(
                    "cymbal",
                    "Cymbals & Perc",
                    3,
                    vec![
                        knob("cymbal.level", "Cym Level"),
                        knob("cymbal.decay", "Cym Decay"),
                        knob("perc.level", "Perc Level"),
                    ],
                ),
            ],
        },
    ]
}
