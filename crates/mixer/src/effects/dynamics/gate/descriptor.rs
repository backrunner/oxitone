//! Parameter tables and descriptor for `oxitone.gate`.

use std::sync::OnceLock;

use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::controls::Control as C;
use crate::effects::descriptor;

pub(super) const BASE: [C; 4] = [
    C::db("thresholdDb", "Threshold", -80.0, 0.0, -40.0),
    C::log("attackMs", "Attack", 0.01, 100.0, 1.0),
    C::linear("holdMs", "Hold", 0.0, 500.0, 50.0),
    C::log("releaseMs", "Release", 1.0, 2000.0, 100.0),
];

pub(super) const EXTRA: [C; 6] = [
    C::db("hysteresisDb", "Hysteresis", 0., 24., 0.),
    C::db("rangeDb", "Range", -120., 0., -120.),
    C::hz("sidechainHpHz", "Detector Low Cut", 20., 4000., 20.),
    C::hz("sidechainLpHz", "Detector High Cut", 500., 20000., 20000.),
    C::choice("flip", "Mode", 1., 0.),
    C::choice("listen", "SC Listen", 1., 0.),
];

pub(super) fn gate_descriptor() -> &'static PluginDescriptor {
    static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();
    oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
        descriptor(
            "oxitone.gate",
            BASE.into_iter().chain(EXTRA).map(C::spec).collect(),
            PluginCapabilities {
                sidechain_input: true,
                reports_tail: false,
                ..Default::default()
            },
        )
    })
}
