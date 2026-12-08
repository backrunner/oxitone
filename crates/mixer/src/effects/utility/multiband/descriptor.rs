//! Descriptor and parameter metadata for `oxitone.multiband`.

use std::sync::OnceLock;

use oxitone_core::wire::{
    ParameterMapping as Map, ParameterSmoothing as Smooth, ParameterUnit as Unit,
};
use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::{descriptor, param};

pub(super) const IDS: [&str; 13] = [
    "depth",
    "upwardDb",
    "downwardRatio",
    "upperThresholdDb",
    "lowerThresholdDb",
    "attackMs",
    "releaseMs",
    "lowHz",
    "highHz",
    "lowGainDb",
    "midGainDb",
    "highGainDb",
    "outputDb",
];

pub(super) const LIMITS: [(f64, f64); 13] = [
    (0., 1.),
    (0., 24.),
    (1., 20.),
    (-36., 0.),
    (-60., -24.),
    (0.1, 100.),
    (10., 1000.),
    (60., 500.),
    (1000., 8000.),
    (-18., 18.),
    (-18., 18.),
    (-18., 18.),
    (-24., 12.),
];

pub(super) fn multiband_descriptor() -> &'static PluginDescriptor {
    static DESC: OnceLock<PluginDescriptor> = OnceLock::new();
    oxitone_graph::cached_descriptor(&DESC, || {
        descriptor(
            "oxitone.multiband",
            vec![
                param(
                    "depth",
                    "Depth",
                    Unit::Normalized,
                    0.,
                    1.,
                    0.5,
                    Smooth::OnePole,
                    Map::Linear,
                ),
                param(
                    "upwardDb",
                    "Maximum Upward Gain",
                    Unit::Db,
                    0.,
                    24.,
                    12.,
                    Smooth::None,
                    Map::Linear,
                ),
                param(
                    "downwardRatio",
                    "Downward Ratio",
                    Unit::Normalized,
                    1.,
                    20.,
                    4.,
                    Smooth::None,
                    Map::Log,
                ),
                param(
                    "upperThresholdDb",
                    "Upper Threshold",
                    Unit::Db,
                    -36.,
                    0.,
                    -18.,
                    Smooth::None,
                    Map::Linear,
                ),
                param(
                    "lowerThresholdDb",
                    "Lower Threshold",
                    Unit::Db,
                    -60.,
                    -24.,
                    -36.,
                    Smooth::None,
                    Map::Linear,
                ),
                param(
                    "attackMs",
                    "Attack",
                    Unit::Normalized,
                    0.1,
                    100.,
                    3.,
                    Smooth::None,
                    Map::Log,
                ),
                param(
                    "releaseMs",
                    "Release",
                    Unit::Normalized,
                    10.,
                    1000.,
                    90.,
                    Smooth::None,
                    Map::Log,
                ),
                param(
                    "lowHz",
                    "Low Crossover",
                    Unit::Hz,
                    60.,
                    500.,
                    180.,
                    Smooth::None,
                    Map::Log,
                ),
                param(
                    "highHz",
                    "High Crossover",
                    Unit::Hz,
                    1000.,
                    8000.,
                    2500.,
                    Smooth::None,
                    Map::Log,
                ),
                param(
                    "lowGainDb",
                    "Low Band",
                    Unit::Db,
                    -18.,
                    18.,
                    0.,
                    Smooth::None,
                    Map::Linear,
                ),
                param(
                    "midGainDb",
                    "Mid Band",
                    Unit::Db,
                    -18.,
                    18.,
                    0.,
                    Smooth::None,
                    Map::Linear,
                ),
                param(
                    "highGainDb",
                    "High Band",
                    Unit::Db,
                    -18.,
                    18.,
                    0.,
                    Smooth::None,
                    Map::Linear,
                ),
                param(
                    "outputDb",
                    "Output",
                    Unit::Db,
                    -24.,
                    12.,
                    0.,
                    Smooth::OnePole,
                    Map::Linear,
                ),
            ],
            PluginCapabilities::default(),
        )
    })
}
