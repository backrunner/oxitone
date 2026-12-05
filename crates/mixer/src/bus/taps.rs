//! Control-thread attachment of lock-free visualizer taps on mixer bus inserts.

use std::sync::Arc;

use super::MixerEngine;
use crate::tap::AudioTap;

/// Handle to one visualizer tap attached to a mixer bus insert slot.
pub struct BusInsertTap {
    pub bus_id: String,
    pub slot: usize,
    pub instance_id: Option<String>,
    pub plugin_id: String,
    pub tap: Arc<AudioTap>,
}

impl MixerEngine {
    /// Control thread only: attach fresh stereo taps to all passthrough
    /// visualizer inserts across every bus.
    pub fn attach_visualizer_taps(&mut self, ring_frames: usize) -> Vec<BusInsertTap> {
        let mut taps = Vec::new();
        for bus in &mut self.buses {
            for (slot_index, slot) in bus.inserts.iter_mut().enumerate() {
                if !slot.passthrough {
                    continue;
                }
                let tap = Arc::new(AudioTap::new(ring_frames));
                slot.tap = Some(tap.clone());
                taps.push(BusInsertTap {
                    bus_id: bus.id.clone(),
                    slot: slot_index,
                    instance_id: slot.instance_id.clone(),
                    plugin_id: slot.plugin_id.clone(),
                    tap,
                });
            }
        }
        taps
    }
}
