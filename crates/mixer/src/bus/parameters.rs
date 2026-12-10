//! Control-thread descriptors and resolved realtime insert setters.

use super::MixerEngine;
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::TransportInfo;
use std::sync::Arc;

impl MixerEngine {
    pub fn bus_index(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn send_index(&self, bus_id: &str, destination_id: &str) -> Option<(usize, usize)> {
        let bus = *self.index.get(bus_id)?;
        let dest = *self.index.get(destination_id)?;
        let send = self.buses[bus]
            .sends
            .iter()
            .position(|slot| slot.dest_index == dest)?;
        Some((bus, send))
    }

    pub fn set_level_at(&mut self, bus: usize, value: f64) {
        self.buses[bus].level.set_target(value as f32);
    }

    pub fn set_balance_at(&mut self, bus: usize, value: f64) {
        self.buses[bus].balance.set_target(value as f32);
    }

    pub fn set_mute_at(&mut self, bus: usize, mute: bool) {
        self.buses[bus].mute = mute;
    }

    pub fn set_master_send_ratio_at(&mut self, bus: usize, ratio: f64) {
        self.buses[bus].master_send_ratio = ratio as f32;
    }

    pub fn set_send_ratio_at(&mut self, bus: usize, send: usize, ratio: f64) {
        self.buses[bus].sends[send].ratio = ratio as f32;
    }

    /// Control thread only: returns immutable tables in insert order.
    pub fn insert_specs(&self, bus: usize) -> Vec<Arc<Vec<ParameterSpec>>> {
        self.buses[bus]
            .inserts
            .iter()
            .map(|s| s.specs.clone())
            .collect()
    }

    /// Resolved indices and validated values only; allocation-free.
    pub fn set_insert_mix_at(&mut self, bus: usize, insert: usize, mix: f64) {
        self.buses[bus].inserts[insert].mix.set_target(mix as f32);
    }

    pub fn set_insert_bypass_at(&mut self, bus: usize, insert: usize, bypass: bool) {
        self.buses[bus].inserts[insert].bypass = bypass;
    }

    pub fn set_insert_parameter_at(&mut self, bus: usize, insert: usize, index: usize, value: f64) {
        self.buses[bus].inserts[insert].pending.set(index, value);
    }

    pub fn set_transport(&mut self, transport: TransportInfo) {
        for bus in &mut self.buses {
            for slot in &mut bus.inserts {
                slot.transport = Some(transport);
            }
        }
    }

    pub fn set_insert_transport(
        &mut self,
        bus: usize,
        insert: usize,
        transport: Option<TransportInfo>,
    ) {
        self.buses[bus].inserts[insert].transport = transport;
    }

    pub fn insert_sync_lookahead_frames(&self, bus: usize, insert: usize) -> u64 {
        self.buses[bus].inserts[insert]
            .instance
            .sync_lookahead_frames()
    }
}
