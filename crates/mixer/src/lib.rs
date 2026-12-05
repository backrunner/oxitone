//! oxitone-mixer — mixer bus processing core and the Phase 1 built-in effect
//! plugins (02-domain-spec.md §Mixer 与 routing, 03-audio-runtime-spec.md
//! §DSP 处理顺序/PDC, 08-plugin-abi.md). Effects implement the
//! `oxitone-graph` Plugin ABI v1 traits; the mixer engine consumes
//! `build_mixer_routing` topological order for deterministic summation,
//! pre/post-fader sends, sidechain detector routing and plugin delay
//! compensation.

pub mod bus;
pub mod effects;
pub mod meter;
pub mod parallel;
pub mod parameter_queue;
pub mod pdc;
pub mod tap;
pub mod visualizers;

pub use bus::{ChannelInput, IndexedChannelInput, MixerEngine};
pub use effects::builtin_effect_plugins;
pub use effects::lfo_duck::lfo_wave;
pub use meter::{BusMeter, TruePeakMeter};
pub use parallel::{ParallelRunner, SequentialRunner};
pub use pdc::{plan_pdc, DelayLine, PdcPlan};
pub use visualizers::{builtin_visualizer_plugins, is_visualizer_plugin, VISUALIZER_PLUGIN_IDS};
