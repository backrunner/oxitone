//! Control-thread bus queries, parameter setters, stem tap management, and reset.

use std::sync::Arc;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::EntityId;
use oxitone_graph::control::NativeControl;

use super::{route, Bus, MixerEngine};
use crate::meter::{BusMeter, TruePeakMeter};
use crate::pdc::PdcPlan;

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

    /// Compilation-time native capability discovery. Never used by the audio callback.
    pub fn native_insert_control(
        &self,
        bus: &str,
        insert: usize,
    ) -> Option<Arc<dyn NativeControl>> {
        self.buses
            .get(*self.index.get(bus)?)?
            .inserts
            .get(insert)?
            .instance
            .native_control()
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
        self.bus_mut(bus_id)?.balance.set_target(value as f32);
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
            route::process::reset(bus);
            for slot in &mut bus.inserts {
                slot.instance.reset();
                slot.dry_delay.reset();
                let target = if slot.bypass { 0.0 } else { 1.0 };
                slot.bypass_target = target;
                slot.bypass_gain = oxitone_dsp::gain_pan::LinearSmoother::new(target);
                slot.first_audio = true;
            }
            for slot in &mut bus.sends {
                slot.delay.reset();
            }
            let audible_target = if bus.mute { 0.0 } else { 1.0 };
            bus.audible_target = audible_target;
            bus.audible_gain = oxitone_dsp::gain_pan::LinearSmoother::new(audible_target);
            bus.first_audio = true;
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
