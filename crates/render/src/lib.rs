//! oxitone-render — RenderGraph assembly, the block renderer, sample-clip
//! playback (`tempoSync` off/stretch/repitch), offline transport, WAV export
//! with stems/loudness, and SMF export (`midi`). See
//! `.agents/docs/03-audio-runtime-spec.md` (DSP 处理顺序, Offline parity),
//! `02-domain-spec.md` (Playback 与 Export 语义) and `06-format-and-export.md`
//! (WAV 导出).
//!
//! Ownership split with `oxitone-graph`: the graph crate compiles the
//! immutable [`oxitone_graph::RenderPlan`] (tempo bake, schedule, automation
//! bindings, sample-clip plans); this crate owns every runtime object built
//! from it — plugin instances, the mixer engine, sample players, the master
//! limiter — because those require depending on `oxitone-instruments` and
//! `oxitone-mixer`, which would be a dependency cycle inside `oxitone-graph`.

pub mod assets;
pub mod bindings;
pub mod build;
pub mod channel;
pub mod clip;
pub mod dispatch;
pub mod effect_targets;
pub mod export;
pub mod graph;
mod insert;
#[cfg(not(target_family = "wasm"))]
pub mod inspection;
pub mod loudness;
pub mod metronome;
#[cfg(feature = "midi-export")]
pub mod midi;
mod output_route;
pub(crate) mod parallel;
mod param_index;
mod param_queue;
pub mod params;
pub mod player;
pub mod plugin_controls;
pub mod plugins;
pub mod preview;
#[cfg(not(target_family = "wasm"))]
pub mod realtime;
pub mod render_audio;
pub mod render_wav;
#[path = "realtime/ring.rs"]
pub mod ring;
pub mod transport;
#[cfg(target_os = "macos")]
pub mod vst3;
pub mod wav;

use std::sync::Arc;

use oxitone_core::error::OxitoneError;
use oxitone_graph::{Plugin, PluginRegistry};

pub use assets::SampleStore;
pub use build::RenderGraphOptions;
pub use graph::RenderGraph;
pub use oxitone_samples::{ChannelLayoutAction, PreparedSample, SampleCache, SampleMetadata};
pub use params::{
    resolve_parameter_event, ParamTargetIndex, ParameterEventInput, QueuedParameterEvent,
};
pub use render_audio::render_audio;
pub use render_wav::{
    render_wav, BitDepth, DitherMode, OutputPolicy, RenderFileReport, RenderOptions, RenderPoint,
    RenderReport, StemMode, TrackMixdown, TrackTap,
};
pub use transport::{Transport, TransportState};

/// Standard plugin assembly: built-in instruments + built-in effects +
/// built-in DAW visualizers (08-plugin-abi.md §加载模型). This is the registry
/// `PluginRegistry::with_builtins` refers to.
pub fn builtin_registry() -> Result<PluginRegistry, OxitoneError> {
    let plugins: Vec<Arc<dyn Plugin>> = oxitone_instruments::builtin_plugins()
        .into_iter()
        .chain(
            oxitone_mixer::builtin_effect_plugins()
                .into_iter()
                .chain(oxitone_mixer::builtin_visualizer_plugins())
                .map(Arc::from),
        )
        .collect();
    PluginRegistry::with_builtins(plugins)
}
