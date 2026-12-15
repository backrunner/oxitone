//! Parameter table and even/odd bass waveshaper for `oxitone.bass-enhancer`.

use std::sync::OnceLock;

use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::controls::Control as C;

pub(super) const TABLE: [C; 8] = [
    C::hz("frequencyHz", "Bass Cutoff", 40., 250., 100.),
    C::linear("harmonics", "Harmonics", 0., 1., 0.45),
    C::db("driveDb", "Drive", 0., 24., 9.),
    C::bipolar("character", "Even / Odd", -1., 1., -0.3),
    C::linear("subAmount", "Sub Weight", 0., 1., 0.2),
    C::hz("rumbleHz", "Rumble Cut", 20., 60., 28.),
    C::linear("dryLow", "Original Bass", 0., 1., 1.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub(super) fn bass_enhancer_descriptor() -> &'static PluginDescriptor {
    static D: OnceLock<PluginDescriptor> = OnceLock::new();
    crate::effects::cached_table_descriptor(
        &D,
        "oxitone.bass-enhancer",
        &TABLE,
        PluginCapabilities::default(),
    )
}

#[inline(always)]
pub(super) fn shape_bass_harmonics(sample: f32, drive: f32, character: f32) -> f32 {
    let xd = sample * drive;
    let t = 0.5 * (character + 1.);
    let even = (xd * xd) / (1. + xd * xd) * 1.6;
    let odd = xd.tanh() - xd / (1. + xd * xd);
    even * (1. - t) + odd * t
}
