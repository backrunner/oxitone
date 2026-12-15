//! Built-in DAW-only visualizer insert plugins (`oxitone.*`, v1.0.0).
//! Programmatic audio execution passes stereo signals straight through with
//! zero modification, zero latency, and zero tail; DAW sessions attach a
//! lock-free [`crate::tap::AudioTap`] on the insert slot itself.

#[cfg(feature = "visualizers")]
use std::sync::OnceLock;

#[cfg(feature = "visualizers")]
use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_graph::Plugin;
#[cfg(feature = "visualizers")]
use oxitone_graph::{
    HostContext, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

#[cfg(feature = "visualizers")]
use crate::effects::{descriptor, enum_param, param, pass_inputs};

pub const VISUALIZER_PLUGIN_IDS: [&str; 5] = [
    "oxitone.spectrum",
    "oxitone.oscilloscope",
    "oxitone.vectorscope",
    "oxitone.spectrogram",
    "oxitone.loudness",
];

pub fn is_visualizer_plugin(plugin_id: &str) -> bool {
    VISUALIZER_PLUGIN_IDS.contains(&plugin_id)
}

/// Shared passthrough instance used by all five built-in visualizers.
#[cfg(feature = "visualizers")]
pub struct PassthroughVisualizer;

#[cfg(feature = "visualizers")]
impl PluginInstance for PassthroughVisualizer {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, _sample_rate: f64, _max_block_size: u32) {}
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        pass_inputs(ctx);
    }
    fn reset(&mut self) {}
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}

#[cfg(feature = "visualizers")]
macro_rules! visualizer_plugin {
    ($name:ident, $cell:ident, $id:expr, $params:expr) => {
        pub struct $name;
        static $cell: OnceLock<PluginDescriptor> = OnceLock::new();
        impl Plugin for $name {
            fn descriptor(&self) -> &PluginDescriptor {
                oxitone_graph::cached_descriptor(&$cell, || {
                    descriptor(
                        $id,
                        $params,
                        PluginCapabilities {
                            audio_passthrough: true,
                            audio_tap: true,
                            ui_only_params: true,
                            ..Default::default()
                        },
                    )
                })
            }

            fn create(&self, _host: &HostContext) -> Box<dyn PluginInstance> {
                Box::new(PassthroughVisualizer)
            }
        }
    };
}

#[cfg(feature = "visualizers")]
visualizer_plugin!(
    SpectrumPlugin,
    SPECTRUM_DESC,
    "oxitone.spectrum",
    vec![
        enum_param("resolution", "Resolution", 0.0, 2.0, 1.0),
        enum_param("channelMode", "Channel mode", 0.0, 2.0, 0.0),
        param(
            "tiltDb",
            "Tilt",
            ParameterUnit::Db,
            -4.5,
            6.0,
            3.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "floorDb",
            "Floor",
            ParameterUnit::Db,
            -120.0,
            -48.0,
            -90.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "smoothing",
            "Smoothing",
            ParameterUnit::Normalized,
            0.0,
            1.0,
            0.65,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        enum_param("peakHold", "Peak hold", 0.0, 1.0, 1.0),
        enum_param("freeze", "Freeze", 0.0, 1.0, 0.0),
    ]
);

#[cfg(feature = "visualizers")]
visualizer_plugin!(
    OscilloscopePlugin,
    OSCILLOSCOPE_DESC,
    "oxitone.oscilloscope",
    vec![
        enum_param("syncMode", "Sync mode", 0.0, 2.0, 0.0),
        param(
            "windowMs",
            "Time window",
            ParameterUnit::Normalized,
            2.0,
            200.0,
            25.0,
            ParameterSmoothing::None,
            ParameterMapping::Log,
        ),
        param(
            "windowBeats",
            "Beat window",
            ParameterUnit::Beats,
            0.125,
            4.0,
            1.0,
            ParameterSmoothing::None,
            ParameterMapping::Log,
        ),
        enum_param("channelMode", "Channel mode", 0.0, 2.0, 0.0),
        param(
            "gainDb",
            "Gain zoom",
            ParameterUnit::Db,
            -18.0,
            24.0,
            0.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "triggerLevel",
            "Trigger level",
            ParameterUnit::Normalized,
            -0.9,
            0.9,
            0.0,
            ParameterSmoothing::None,
            ParameterMapping::Bipolar,
        ),
        enum_param("freeze", "Freeze", 0.0, 1.0, 0.0),
    ]
);

#[cfg(feature = "visualizers")]
visualizer_plugin!(
    VectorscopePlugin,
    VECTORSCOPE_DESC,
    "oxitone.vectorscope",
    vec![
        enum_param("mode", "Display mode", 0.0, 1.0, 0.0),
        param(
            "persistence",
            "Persistence",
            ParameterUnit::Normalized,
            0.0,
            1.0,
            0.60,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "gainDb",
            "Gain zoom",
            ParameterUnit::Db,
            -12.0,
            24.0,
            0.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        enum_param("freeze", "Freeze", 0.0, 1.0, 0.0),
    ]
);

#[cfg(feature = "visualizers")]
visualizer_plugin!(
    SpectrogramPlugin,
    SPECTROGRAM_DESC,
    "oxitone.spectrogram",
    vec![
        enum_param("resolution", "Resolution", 0.0, 2.0, 1.0),
        enum_param("speed", "Scroll speed", 0.0, 2.0, 1.0),
        enum_param("channelMode", "Channel mode", 0.0, 2.0, 0.0),
        param(
            "floorDb",
            "Floor",
            ParameterUnit::Db,
            -108.0,
            -36.0,
            -84.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "tiltDb",
            "Tilt",
            ParameterUnit::Db,
            -3.0,
            6.0,
            3.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        enum_param("palette", "Color palette", 0.0, 2.0, 0.0),
        enum_param("freeze", "Freeze", 0.0, 1.0, 0.0),
    ]
);

#[cfg(feature = "visualizers")]
visualizer_plugin!(
    LoudnessPlugin,
    LOUDNESS_DESC,
    "oxitone.loudness",
    vec![
        param(
            "targetLufs",
            "Target loudness",
            ParameterUnit::Db,
            -30.0,
            -6.0,
            -14.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "historySeconds",
            "History window",
            ParameterUnit::Seconds,
            5.0,
            60.0,
            15.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        param(
            "rangeDb",
            "Meter range",
            ParameterUnit::Db,
            18.0,
            72.0,
            48.0,
            ParameterSmoothing::None,
            ParameterMapping::Linear,
        ),
        enum_param("freeze", "Freeze", 0.0, 1.0, 0.0),
    ]
);

/// Built-in DAW-only visualizers registered alongside instruments and effects.
pub fn builtin_visualizer_plugins() -> Vec<Box<dyn Plugin>> {
    #[cfg(feature = "visualizers")]
    {
        vec![
            Box::new(SpectrumPlugin),
            Box::new(OscilloscopePlugin),
            Box::new(VectorscopePlugin),
            Box::new(SpectrogramPlugin),
            Box::new(LoudnessPlugin),
        ]
    }
    #[cfg(not(feature = "visualizers"))]
    {
        Vec::new()
    }
}
