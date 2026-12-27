//! Mixer bus engine (02-domain-spec.md §Mixer 与 routing, 03-audio-runtime
//! §DSP 处理顺序). Buses are processed in `build_mixer_routing` topological
//! order: deterministic input summation → insert chain → pre-fader send
//! taps → fader (level/balance, mute/solo) → post-fader send taps →
//! `masterSendRatio` → meter. Sidechain sends feed only the destination
//! insert chain's detector inputs and never enter the audio sum; every send
//! edge (audio and detector) carries its PDC compensation delay. Summation
//! order is fixed by the topological order and edge sort order, so output
//! is bitwise deterministic for the same inputs.

use std::collections::BTreeMap;

mod accessors;
mod build;
mod insert;
mod parameters;
mod process;
mod route;
mod sum;
mod taps;
use sum::{StereoSum, SumDelay};

pub use taps::BusInsertTap;

use oxitone_core::wire::EntityId;
use oxitone_dsp::gain_pan::{LinearSmoother, OnePoleSmoother};
use oxitone_graph::abi::{PluginInstance, TransportInfo};

use crate::meter::{BusMeter, TruePeakMeter};
use crate::pdc::{DelayLine, PdcPlan};

/// Stereo input of one source channel summed into a bus for one block.
/// The caller (compiler) fixes the slice order — it is part of the
/// deterministic summation order.
pub struct ChannelInput<'a> {
    pub bus_id: &'a str,
    pub left: &'a [f32],
    pub right: &'a [f32],
}

/// Pre-resolved version of [`ChannelInput`] using a compile-time bus index so
/// the realtime path performs no map lookups.
pub struct IndexedChannelInput<'a> {
    pub bus_index: usize,
    pub left: &'a [f32],
    pub right: &'a [f32],
}

pub(self) struct InsertSlot {
    pub(self) plugin_id: String,
    pub(self) instance_id: Option<String>,
    pub(self) passthrough: bool,
    pub(self) audio_tap: bool,
    pub(self) tap: Option<std::sync::Arc<crate::tap::AudioTap>>,
    pub(self) instance: Box<dyn PluginInstance>,
    pub(self) sidechain: Option<route::SidechainInput>,
    pub(self) inputs: Vec<route::InputRoute>,
    pub(self) outputs: Vec<route::OutputRoute>,
    pub(self) param_ids: Vec<String>,
    pub(self) specs: std::sync::Arc<Vec<oxitone_core::wire::ParameterSpec>>,
    pub(self) pending: crate::parameter_queue::ParameterQueue,
    pub(self) transport: Option<TransportInfo>,
    pub(self) mix: OnePoleSmoother,
    pub(self) bypass: bool,
    pub(self) bypass_gain: LinearSmoother,
    pub(self) bypass_target: f32,
    pub(self) bypass_ramp_samples: u32,
    pub(self) first_audio: bool,
    pub(self) dry_delay: DelayLine,
    pub(self) dry_l: Vec<f32>,
    pub(self) dry_r: Vec<f32>,
}

pub(self) struct SendSlot {
    pub(self) dest_index: usize,
    pub(self) sidechain: bool,
    pub(self) pre_fader: bool,
    pub(self) ratio: f32,
    pub(self) delay: DelayLine,
}

pub(self) struct Bus {
    pub(self) id: EntityId,
    pub(self) is_master: bool,
    pub(self) inserts: Vec<InsertSlot>,
    pub(self) level: OnePoleSmoother,
    pub(self) balance: OnePoleSmoother,
    pub(self) audible_gain: LinearSmoother,
    pub(self) audible_target: f32,
    pub(self) mute_ramp_samples: u32,
    pub(self) first_audio: bool,
    pub(self) mute: bool,
    pub(self) solo: bool,
    pub(self) master_send_ratio: f32,
    pub(self) sends: Vec<SendSlot>,
    pub(self) input_sends: Vec<route::InputSend>,
    pub(self) input_delay: SumDelay,
    pub(self) input: StereoSum,
    pub(self) detector: StereoSum,
    pub(self) master_delay: DelayLine,
    pub(self) sum_l: Vec<f32>,
    pub(self) sum_r: Vec<f32>,
    pub(self) work_l: Vec<f32>,
    pub(self) work_r: Vec<f32>,
    pub(self) out_l: Vec<f32>,
    pub(self) out_r: Vec<f32>,
    pub(self) meter: BusMeter,
}

/// Compiled mixer: owns bus state, insert instances and PDC delays.
pub struct MixerEngine {
    pub(self) sample_rate: f64,
    pub(self) max_block: usize,
    pub(self) buses: Vec<Bus>,
    /// Independent topological levels (sorted ascending by bus index within each
    /// level; Master alone in the final level). Buses in the same level have no
    /// send/sidechain/route edges between them and can run DSP in parallel.
    pub(self) dag_levels: Vec<Vec<usize>>,
    pub(self) index: BTreeMap<EntityId, usize>,
    pub(self) respect_solo: bool,
    pub(self) pdc: PdcPlan,
    pub(self) true_peak: TruePeakMeter,
    /// Optional per-bus tap of the delayed, ratio-scaled contribution each
    /// bus delivers to Master (post-fader, post-PDC). Disabled by default;
    /// enabling it adds one extra mix pass per non-master bus per block.
    /// Used by offline stem export so `sum(stems) == master` holds
    /// sample-aligned. Purely additive: `process_block` output is identical
    /// whether or not taps are enabled.
    pub(self) stem_taps: Option<Vec<[Vec<f32>; 2]>>,
    pub(self) stem_block: Option<Vec<[Vec<f32>; 2]>>,
}
