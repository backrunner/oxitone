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

mod build;
mod controls;
mod insert_build;
mod insert_process;
mod parameters;
mod process;
mod route_build;
mod route_process;
mod routes;
mod taps;

pub use taps::BusInsertTap;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::EntityId;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::abi::PluginInstance;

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

struct InsertSlot {
    plugin_id: String,
    instance_id: Option<String>,
    passthrough: bool,
    tap: Option<std::sync::Arc<crate::tap::AudioTap>>,
    instance: Box<dyn PluginInstance>,
    sidechain: Option<routes::SidechainInput>,
    inputs: Vec<routes::InputRoute>,
    outputs: Vec<routes::OutputRoute>,
    param_ids: Vec<String>,
    specs: std::sync::Arc<Vec<oxitone_core::wire::ParameterSpec>>,
    pending: crate::parameter_queue::ParameterQueue,
    mix: OnePoleSmoother,
    bypass: bool,
    dry_delay: DelayLine,
    dry_l: Vec<f32>,
    dry_r: Vec<f32>,
}

struct SendSlot {
    dest_index: usize,
    sidechain: bool,
    pre_fader: bool,
    ratio: f32,
    delay: DelayLine,
}

struct Bus {
    id: EntityId,
    is_master: bool,
    inserts: Vec<InsertSlot>,
    level: OnePoleSmoother,
    balance: f32,
    mute: bool,
    solo: bool,
    master_send_ratio: f32,
    sends: Vec<SendSlot>,
    input_sends: Vec<routes::InputSend>,
    input_delay: DelayLine,
    master_delay: DelayLine,
    sum_l: Vec<f32>,
    sum_r: Vec<f32>,
    sc_l: Vec<f32>,
    sc_r: Vec<f32>,
    work_l: Vec<f32>,
    work_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    meter: BusMeter,
}

/// Compiled mixer: owns bus state, insert instances and PDC delays.
pub struct MixerEngine {
    sample_rate: f64,
    max_block: usize,
    buses: Vec<Bus>,
    /// Independent topological levels (sorted ascending by bus index within each
    /// level; Master alone in the final level). Buses in the same level have no
    /// send/sidechain/route edges between them and can run DSP in parallel.
    dag_levels: Vec<Vec<usize>>,
    index: BTreeMap<EntityId, usize>,
    respect_solo: bool,
    pdc: PdcPlan,
    true_peak: TruePeakMeter,
    /// Optional per-bus tap of the delayed, ratio-scaled contribution each
    /// bus delivers to Master (post-fader, post-PDC). Disabled by default;
    /// enabling it adds one extra mix pass per non-master bus per block.
    /// Used by offline stem export so `sum(stems) == master` holds
    /// sample-aligned. Purely additive: `process_block` output is identical
    /// whether or not taps are enabled.
    stem_taps: Option<Vec<[Vec<f32>; 2]>>,
    stem_block: Option<Vec<[Vec<f32>; 2]>>,
}

impl MixerEngine {
    /// Total internal graph latency in frames (Master output latency).
    pub fn graph_latency_frames(&self) -> u64 {
        self.pdc.graph_latency_frames
    }

    pub fn pdc_plan(&self) -> &PdcPlan {
        &self.pdc
    }

    /// Bus IDs in processing (topological) order.
    pub fn bus_order(&self) -> Vec<EntityId> {
        self.buses.iter().map(|b| b.id.clone()).collect()
    }

    /// Solo is a monitoring policy (02-domain-spec.md); exports leave this
    /// off unless render options request `respectSolo`.
    pub fn set_respect_solo(&mut self, respect: bool) {
        self.respect_solo = respect;
    }

    fn bus_mut(&mut self, bus_id: &str) -> Result<&mut Bus, OxitoneError> {
        let index = self.index.get(bus_id).copied().ok_or_else(|| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("unknown mixer bus {bus_id:?}"),
            )
        })?;
        Ok(&mut self.buses[index])
    }

    pub fn set_level(&mut self, bus_id: &str, value: f64) -> Result<(), OxitoneError> {
        self.bus_mut(bus_id)?.level.set_target(value as f32);
        Ok(())
    }

    pub fn set_balance(&mut self, bus_id: &str, value: f64) -> Result<(), OxitoneError> {
        self.bus_mut(bus_id)?.balance = value as f32;
        Ok(())
    }

    pub fn set_mute(&mut self, bus_id: &str, mute: bool) -> Result<(), OxitoneError> {
        self.bus_mut(bus_id)?.mute = mute;
        Ok(())
    }

    pub fn set_solo(&mut self, bus_id: &str, solo: bool) -> Result<(), OxitoneError> {
        self.bus_mut(bus_id)?.solo = solo;
        Ok(())
    }

    pub fn set_master_send_ratio(&mut self, bus_id: &str, ratio: f64) -> Result<(), OxitoneError> {
        self.bus_mut(bus_id)?.master_send_ratio = ratio as f32;
        Ok(())
    }

    pub fn set_send_ratio(
        &mut self,
        bus_id: &str,
        destination_id: &str,
        ratio: f64,
    ) -> Result<(), OxitoneError> {
        let dest = self.index.get(destination_id).copied().ok_or_else(|| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("unknown mixer bus {destination_id:?}"),
            )
        })?;
        let bus = self.bus_mut(bus_id)?;
        for slot in &mut bus.sends {
            if slot.dest_index == dest {
                slot.ratio = ratio as f32;
                return Ok(());
            }
        }
        Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("no send from {bus_id:?} to {destination_id:?}"),
        ))
    }

    /// Queue a block-boundary parameter event for one insert. Control
    /// thread. Unknown parameter IDs are rejected; the latest value for the
    /// same parameter wins within a render segment.
    pub fn set_insert_parameter(
        &mut self,
        bus_id: &str,
        insert: usize,
        parameter_id: &str,
        value: f64,
    ) -> Result<(), OxitoneError> {
        let bus = self.bus_mut(bus_id)?;
        let slot = bus.inserts.get_mut(insert).ok_or_else(|| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("no insert #{insert} on bus {bus_id:?}"),
            )
        })?;
        let index = slot
            .param_ids
            .iter()
            .position(|id| id == parameter_id)
            .ok_or_else(|| {
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("unknown parameter {parameter_id:?} on bus {bus_id:?}"),
                )
            })?;
        slot.pending.set(index, value);
        Ok(())
    }

    pub fn meter(&self, bus_id: &str) -> Option<&BusMeter> {
        self.index.get(bus_id).map(|&i| &self.buses[i].meter)
    }

    /// Borrow a bus's post-fader output by a prepare-resolved index; no allocation.
    pub fn preview_output(&self, index: usize) -> (&[f32], &[f32]) {
        let bus = &self.buses[index];
        (&bus.out_l, &bus.out_r)
    }

    /// Enable/disable per-bus stem taps of the Master-route contribution.
    /// Control thread; allocates on first enable. Tap buffers are indexed by
    /// bus position in [`MixerEngine::bus_order`] (Master's slot stays zero).
    pub fn enable_stem_taps(&mut self, enabled: bool) {
        if enabled {
            self.stem_block.get_or_insert_with(|| {
                vec![[vec![0.0; self.max_block], vec![0.0; self.max_block]]; self.buses.len()]
            });
            let taps = self.stem_taps.get_or_insert_with(|| {
                vec![[vec![0.0; self.max_block], vec![0.0; self.max_block]]; self.buses.len()]
            });
            for tap in taps.iter_mut() {
                tap[0].fill(0.0);
                tap[1].fill(0.0);
            }
        } else {
            self.stem_taps = None;
            self.stem_block = None;
        }
    }

    pub fn capture_stem_segment(&mut self, offset: usize, frames: usize) {
        if let (Some(taps), Some(block)) = (&self.stem_taps, &mut self.stem_block) {
            for (src, dst) in taps.iter().zip(block.iter_mut()) {
                for c in 0..2 {
                    dst[c][offset..offset + frames].copy_from_slice(&src[c][..frames]);
                }
            }
        }
    }

    /// Last block's tapped Master-route contribution of `bus_id`
    /// (post-fader, `masterSendRatio` applied, PDC delay applied). Sum of all
    /// taps equals the Master bus input for the same block. `None` when stem
    /// taps are disabled or the bus is unknown/Master.
    pub fn stem_output(&self, bus_id: &str) -> Option<(&[f32], &[f32])> {
        let taps = self.stem_block.as_ref()?;
        let &index = self.index.get(bus_id)?;
        if self.buses[index].is_master {
            return None;
        }
        Some((&taps[index][0], &taps[index][1]))
    }

    /// Master-only 4x oversampled true-peak estimate.
    pub fn master_true_peak(&self) -> &TruePeakMeter {
        &self.true_peak
    }

    /// Control thread: clear insert state, compensation delays and meters.
    pub fn reset(&mut self) {
        for bus in &mut self.buses {
            route_process::reset(bus);
            for slot in &mut bus.inserts {
                slot.instance.reset();
                slot.dry_delay.reset();
            }
            for slot in &mut bus.sends {
                slot.delay.reset();
            }
            bus.master_delay.reset();
            bus.meter.reset();
        }
        if let Some(taps) = &mut self.stem_taps {
            for tap in taps.iter_mut() {
                tap[0].fill(0.0);
                tap[1].fill(0.0);
            }
        }
        self.true_peak.reset();
    }
}
