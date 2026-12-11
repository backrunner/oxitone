//! Mixer bus pruning, send/sidechain mapping, and DAG cycle detection.

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::wire::{MixerChannelSpec, SendSpec};

use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedEffectSlot, ImportedMixerBus, ImportedProject};

pub const MASTER_ID: &str = "mix_master";

/// Mapped mixer buses plus lookup tables for channels, automation, and TS codegen comments.
#[derive(Debug)]
pub struct MappedMixer {
    pub buses: Vec<MixerChannelSpec>,
    /// Source FL bus index -> Oxitone bus ID (`0 -> "mix_master"`, `k -> "mix_00k"`).
    pub bus_ids: BTreeMap<usize, String>,
    /// Unmapped FX slots preserved per bus ID for TS emitter comments.
    pub fx_notes: BTreeMap<String, Vec<ImportedEffectSlot>>,
}

/// Build Oxitone mixer buses from the IR, breaking any send/sidechain cycles cleanly.
pub fn map_mixer(
    project: &ImportedProject,
    keep_empty: bool,
    diagnostics: &mut DiagnosticCollector,
) -> MappedMixer {
    let mut raw_by_idx: BTreeMap<usize, &ImportedMixerBus> = BTreeMap::new();
    for bus in &project.mixer_buses {
        raw_by_idx.insert(bus.source_index, bus);
    }

    let mut active_indices: BTreeSet<usize> = BTreeSet::new();
    active_indices.insert(0);
    for ch in &project.channels {
        active_indices.insert(ch.mixer_bus_index);
    }
    for bus in &project.mixer_buses {
        let non_default = bus.name.is_some()
            || (bus.level - 1.0).abs() > 1e-4
            || bus.balance.abs() > 1e-4
            || bus.mute
            || bus.solo
            || !bus.fx_slots.is_empty()
            || bus.sends.iter().any(|s| s.target_bus_index != 0);
        if keep_empty || non_default {
            active_indices.insert(bus.source_index);
            for send in &bus.sends {
                active_indices.insert(send.target_bus_index);
            }
        }
    }

    let mut bus_ids = BTreeMap::new();
    for &idx in &active_indices {
        let id = if idx == 0 {
            MASTER_ID.to_string()
        } else {
            format!("mix_{idx:03}")
        };
        bus_ids.insert(idx, id);
    }

    let mut fx_notes: BTreeMap<String, Vec<ImportedEffectSlot>> = BTreeMap::new();
    let mut buses = Vec::with_capacity(active_indices.len());
    for &idx in &active_indices {
        let bus_id = bus_ids[&idx].clone();
        let raw = raw_by_idx.get(&idx).copied();
        let is_master = idx == 0;

        let mut master_send_ratio = if is_master { None } else { Some(1.0) };
        let mut sends: Vec<SendSpec> = Vec::new();
        let mut seen_dest: BTreeSet<String> = BTreeSet::new();

        if let Some(src) = raw {
            if !is_master && !src.sends.is_empty() {
                master_send_ratio = Some(0.0);
                for send in &src.sends {
                    if send.target_bus_index == 0 {
                        master_send_ratio = Some(send.ratio.clamp(0.0, 1.0));
                        continue;
                    }
                    if send.target_bus_index == idx {
                        continue;
                    }
                    let Some(dest_id) = bus_ids.get(&send.target_bus_index) else {
                        continue;
                    };
                    if !seen_dest.insert(dest_id.clone()) {
                        continue;
                    }
                    // In Oxitone, `sidechain: true` isolates detector routing; `ratio` is the
                    // detector gain (never 0, otherwise the detector receives silence!).
                    let ratio = if send.sidechain {
                        1.0
                    } else {
                        send.ratio.clamp(0.0, 1.0)
                    };
                    sends.push(SendSpec {
                        destination_id: dest_id.clone(),
                        ratio,
                        pre_fader: if send.pre_fader { Some(true) } else { None },
                        sidechain: if send.sidechain { Some(true) } else { None },
                    });
                }
            }
            for fx in &src.fx_slots {
                diagnostics.warn(
                    "IMPORT_EFFECT_UNMAPPED",
                    format!(
                        "mixer bus {} slot {} plugin {:?} is not mapped in MVP (left as comment placeholder)",
                        bus_id, fx.slot_index, fx.plugin_name
                    ),
                    Some(format!("mixer[{idx}].inserts[{}]", fx.slot_index)),
                );
            }
            if !src.fx_slots.is_empty() {
                fx_notes.insert(bus_id.clone(), src.fx_slots.clone());
            }
        }

        buses.push(MixerChannelSpec {
            id: bus_id,
            name: raw.and_then(|r| r.name.clone()).or_else(|| {
                Some(if is_master {
                    "Master".into()
                } else {
                    format!("Insert {idx}")
                })
            }),
            level: raw.map_or(1.0, |r| r.level.clamp(0.0, 2.0)),
            balance: raw.map_or(0.0, |r| r.balance.clamp(-1.0, 1.0)),
            master_send_ratio,
            inserts: Vec::new(),
            insert_routes: None,
            sends,
            mute: raw.filter(|r| r.mute).map(|_| true),
            solo: raw.filter(|r| r.solo).map(|_| true),
        });
    }

    break_mixer_cycles(&mut buses, diagnostics);
    MappedMixer {
        buses,
        bus_ids,
        fx_notes,
    }
}

/// Deterministically break any send/sidechain cycles so the resulting mixer graph is a valid DAG.
pub fn break_mixer_cycles(buses: &mut [MixerChannelSpec], diagnostics: &mut DiagnosticCollector) {
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for bus in buses.iter() {
        adj.insert(
            bus.id.clone(),
            bus.sends.iter().map(|s| s.destination_id.clone()).collect(),
        );
    }

    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    let mut to_remove: BTreeSet<(String, String)> = BTreeSet::new();
    let keys: Vec<String> = adj.keys().cloned().collect();
    for node in keys {
        if state.get(&node).copied().unwrap_or(0) == 0 {
            dfs_break(&node, &adj, &mut state, &mut to_remove);
        }
    }

    if !to_remove.is_empty() {
        for bus in buses.iter_mut() {
            bus.sends.retain(|send| {
                let drop = to_remove.contains(&(bus.id.clone(), send.destination_id.clone()));
                if drop {
                    diagnostics.warn(
                        "IMPORT_MIXER_CYCLE_BROKEN",
                        format!(
                            "removed cyclic mixer send {} -> {} to satisfy Oxitone DAG requirement",
                            bus.id, send.destination_id
                        ),
                        Some(format!("mixer.{}", bus.id)),
                    );
                }
                !drop
            });
        }
    }
}

fn dfs_break(
    node: &str,
    adj: &BTreeMap<String, Vec<String>>,
    state: &mut BTreeMap<String, u8>,
    to_remove: &mut BTreeSet<(String, String)>,
) {
    state.insert(node.to_string(), 1);
    if let Some(neighbors) = adj.get(node) {
        for next in neighbors {
            match state.get(next).copied().unwrap_or(0) {
                1 => {
                    to_remove.insert((node.to_string(), next.clone()));
                }
                0 => dfs_break(next, adj, state, to_remove),
                _ => {}
            }
        }
    }
    state.insert(node.to_string(), 2);
}

#[cfg(test)]
#[path = "../../tests/unit/mixer_graph.rs"]
mod tests;
