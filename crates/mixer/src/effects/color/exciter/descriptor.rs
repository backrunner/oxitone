//! Parameter table, descriptor, and fast Padé saturator for `oxitone.exciter`.

use std::sync::OnceLock;

use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::controls::Control as C;

pub(super) const TABLE: [C; 11] = [
    C::hz("lowHz", "Low Split", 60., 500., 180.),
    C::hz("highHz", "High Split", 1000., 10000., 3200.),
    C::db("lowDriveDb", "Low Drive", 0., 30., 6.),
    C::linear("lowAmount", "Low Amount", 0., 1., 0.),
    C::db("midDriveDb", "Mid Drive", 0., 30., 9.),
    C::linear("midAmount", "Mid Amount", 0., 1., 0.15),
    C::db("highDriveDb", "High Drive", 0., 30., 12.),
    C::linear("highAmount", "High Amount", 0., 1., 0.35),
    C::bipolar("color", "Harmonic Color", -1., 1., 0.),
    C::hz("lowpassHz", "Air Ceiling", 4000., 20000., 18000.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub(super) fn exciter_descriptor() -> &'static PluginDescriptor {
    static D: OnceLock<PluginDescriptor> = OnceLock::new();
    crate::effects::cached_table_descriptor(
        &D,
        "oxitone.exciter",
        &TABLE,
        PluginCapabilities::default(),
    )
}

/// Fast C²-smooth rational Padé approximation of `tanh(x)` clamped to `[-1, 1]`
/// at `|x| = 3` (where `f(3) = 1`, `f'(3) = 0`, `f''(3) = 0`). Auto-vectorizes
/// to 4-wide NEON/SSE without scalar libm calls.
#[inline(always)]
pub(super) fn fast_tanh(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}
