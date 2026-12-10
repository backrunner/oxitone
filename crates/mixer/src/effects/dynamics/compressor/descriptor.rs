//! Descriptor table for `oxitone.compressor`.

use std::sync::OnceLock;

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::{controls::Control, descriptor, enum_param, lfo_duck::LFO_CONTROLS, param};

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

pub(super) fn compressor_descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
        let mut params = vec![
            param(
                "thresholdDb",
                "Threshold",
                ParameterUnit::Db,
                -60.0,
                0.0,
                -18.0,
                ParameterSmoothing::Linear,
                ParameterMapping::Linear,
            ),
            param(
                "ratio",
                "Ratio",
                ParameterUnit::Normalized,
                1.0,
                40.0,
                4.0,
                ParameterSmoothing::Linear,
                ParameterMapping::Log,
            ),
            param(
                "attackMs",
                "Attack",
                ParameterUnit::Normalized,
                0.1,
                200.0,
                10.0,
                ParameterSmoothing::Linear,
                ParameterMapping::Log,
            ),
            param(
                "releaseMs",
                "Release",
                ParameterUnit::Normalized,
                10.0,
                2000.0,
                150.0,
                ParameterSmoothing::Linear,
                ParameterMapping::Log,
            ),
            param(
                "kneeDb",
                "Knee",
                ParameterUnit::Db,
                0.0,
                24.0,
                6.0,
                ParameterSmoothing::Linear,
                ParameterMapping::Linear,
            ),
            param(
                "makeupDb",
                "Makeup",
                ParameterUnit::Db,
                0.0,
                24.0,
                0.0,
                ParameterSmoothing::OnePole,
                ParameterMapping::Linear,
            ),
            enum_param("detector", "Detector (0=peak 1=rms)", 0.0, 1.0, 0.0),
            Control::hz("sidechainHighpassHz", "Detector Highpass", 20., 2000., 20.).spec(),
        ];
        params.extend(LFO_CONTROLS.map(Control::spec));
        descriptor(
            "oxitone.compressor",
            params,
            PluginCapabilities {
                sidechain_input: true,
                reports_tail: false,
                transport_aware: true,
                ..Default::default()
            },
        )
    })
}
