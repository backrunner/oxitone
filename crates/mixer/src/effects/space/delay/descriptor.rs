//! Parameter tables and descriptor for `oxitone.delay`.

use std::sync::OnceLock;

use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::controls::Control as C;
use crate::effects::descriptor;

pub(super) const MAX_DELAY_SECONDS: f64 = 24.0;

pub(super) const BASE: [C; 7] = [
    C::beats(
        "timeBeats",
        "Time (beats, compiler-converted)",
        0.03125,
        8.0,
        0.5,
    ),
    C::seconds(
        "timeSeconds",
        "Time (seconds, DSP-facing)",
        0.001,
        MAX_DELAY_SECONDS,
        0.25,
    ),
    C::linear("feedback", "Feedback", 0.0, 0.95, 0.35),
    C::hz(
        "feedbackFilterHz",
        "Feedback Filter",
        100.0,
        18_000.0,
        8000.0,
    ),
    C::choice("pingPong", "Ping Pong", 1.0, 0.0),
    C::hz("highpassHz", "Feedback Low Cut", 20.0, 2000.0, 20.0),
    C::linear("ducking", "Wet Ducking", 0.0, 1.0, 0.0),
];

pub(super) const EXTRA: [C; 4] = [
    C::bipolar("stereoOffset", "Stereo Offset", -0.25, 0.25, 0.0),
    C::linear("saturation", "Tape Saturation", 0.0, 1.0, 0.0),
    C::hz("modRateHz", "Mod Rate", 0.05, 6.0, 0.5),
    C::linear("modDepth", "Mod Depth", 0.0, 1.0, 0.0),
];

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

pub(super) fn delay_descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
        descriptor(
            "oxitone.delay",
            BASE.into_iter().chain(EXTRA).map(C::spec).collect(),
            PluginCapabilities {
                sidechain_input: false,
                reports_tail: true,
                ..Default::default()
            },
        )
    })
}
