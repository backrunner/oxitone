//! Mixer bus pruning, send/sidechain mapping, OXP/VST3 FX chain mapping, and DAG cycle breaking.

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::wire::{EffectRef, MixerChannelSpec, SendSpec};

use super::plugins::map_mixer_effect_slot;
pub use super::plugins::TsMixerInsert;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedEffectSlot, ImportedMixerBus, ImportedProject};
use crate::options::ImportOptions;

pub const MASTER_ID: &str = "mix_master";

/// Mapped mixer buses plus lookup tables for channels, automation, TS inserts, and comments.
#[derive(Debug)]
pub struct MappedMixer {
    pub buses: Vec<MixerChannelSpec>,
    /// Source FL bus index -> Oxitone bus ID (`0 -> "mix_master"`, `k -> "mix_00k"`).
    pub bus_ids: BTreeMap<usize, String>,
    /// Unmapped FX slots preserved per bus ID for TS emitter comments.
    pub fx_notes: BTreeMap<String, Vec<ImportedEffectSlot>>,
    /// Exact FL slot-ordered inserts per bus for `src/mix.ts` (substitutes local VST3 in-place).
    pub ts_inserts: BTreeMap<String, Vec<TsMixerInsert>>,
}

/// Build Oxitone mixer buses from the IR, pruning unused empty inserts and breaking send cycles.
pub fn map_mixer(
    project: &ImportedProject,
    options: &ImportOptions,
    diagnostics: &mut DiagnosticCollector,
) -> MappedMixer {
    let mut raw_by_idx: BTreeMap<usize, &ImportedMixerBus> = BTreeMap::new();
    for bus in &project.mixer_buses {
        raw_by_idx.insert(bus.source_index, bus);
    }

    let active_indices = compute_active_buses(project, &raw_by_idx, options.keep_empty_mixer);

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
    let mut ts_inserts: BTreeMap<String, Vec<TsMixerInsert>> = BTreeMap::new();
    let mut buses = Vec::with_capacity(active_indices.len());

    for &idx in &active_indices {
        let bus_id = bus_ids[&idx].clone();
        let raw = raw_by_idx.get(&idx).copied();
        let is_master = idx == 0;

        let mut master_send_ratio = if is_master { None } else { Some(1.0) };
        let mut sends: Vec<SendSpec> = Vec::new();
        let mut seen_dest: BTreeSet<String> = BTreeSet::new();
        let mut inserts: Vec<EffectRef> = Vec::new();

        if let Some(src) = raw {
            if !is_master && (src.has_explicit_routing || !src.sends.is_empty()) {
                master_send_ratio = Some(0.0);
                for send in &src.sends {
                    if send.target_bus_index == 0 {
                        master_send_ratio = Some(send.ratio.clamp(0.0, 1.0));
                        continue;
                    }
                    if send.target_bus_index == idx {
                        continue;
                    }
                    // Only emit sends (especially zero-gain FL sidechains) to active destinations,
                    // filtering out FL Studio's default unreferenced legacy send tracks 100..103.
                    let Some(dest_id) = bus_ids.get(&send.target_bus_index) else {
                        continue;
                    };
                    if !seen_dest.insert(dest_id.clone()) {
                        continue;
                    }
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

            let mut unmapped_for_bus = Vec::new();
            let mut bus_ts_inserts = Vec::new();
            for fx in &src.fx_slots {
                let mapped_slot = map_mixer_effect_slot(idx, &bus_id, fx, options, diagnostics);
                if let Some(binding) = mapped_slot.vst3_binding {
                    let mix = if (fx.mix - 1.0).abs() > 1e-4 {
                        Some(fx.mix.clamp(0.0, 1.0))
                    } else {
                        None
                    };
                    let bypass = if fx.bypass { Some(true) } else { None };
                    // Keep portable OXP fallback on the snapshot, but substitute VST3 in-place for TS.
                    inserts.extend(mapped_slot.portable_effects);
                    bus_ts_inserts.push(TsMixerInsert::Vst3 {
                        binding,
                        mix,
                        bypass,
                    });
                } else {
                    for portable in mapped_slot.portable_effects {
                        bus_ts_inserts.push(TsMixerInsert::Portable(portable.clone()));
                        inserts.push(portable);
                    }
                }
                if let Some(note) = mapped_slot.unmapped_note {
                    unmapped_for_bus.push(note);
                }
            }
            if !bus_ts_inserts.is_empty() {
                ts_inserts.insert(bus_id.clone(), bus_ts_inserts);
            }
            if !unmapped_for_bus.is_empty() {
                fx_notes.insert(bus_id.clone(), unmapped_for_bus);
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
            inserts,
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
        ts_inserts,
    }
}

/// Determine which mixer buses are genuinely active.
///
/// Unlike audio sends (`ratio > 0`), FL Studio's default templates wire every insert to legacy
/// Send tracks 100..103 at zero gain (`sidechain = true`). Therefore zero-gain sidechain edges
/// never force an otherwise empty destination bus to stay alive.
fn compute_active_buses(
    project: &ImportedProject,
    raw_by_idx: &BTreeMap<usize, &ImportedMixerBus>,
    keep_empty: bool,
) -> BTreeSet<usize> {
    let mut active = BTreeSet::new();
    active.insert(0);

    for ch in &project.channels {
        active.insert(ch.mixer_bus_index);
    }

    for lane in &project.automation_lanes {
        match lane.target {
            crate::ir::ImportedAutomationTarget::MixerLevel(idx)
            | crate::ir::ImportedAutomationTarget::MixerBalance(idx)
            | crate::ir::ImportedAutomationTarget::MixerMute(idx) => {
                active.insert(idx);
            }
            crate::ir::ImportedAutomationTarget::MixerSend {
                source_bus,
                target_bus,
            } => {
                active.insert(source_bus);
                active.insert(target_bus);
            }
            _ => {}
        }
    }

    for bus in &project.mixer_buses {
        let has_nonzero_nonmaster_send = bus
            .sends
            .iter()
            .any(|s| s.target_bus_index != 0 && !s.sidechain && s.ratio > 0.0);
        let non_default = bus.name.is_some()
            || (bus.level - 1.0).abs() > 1e-4
            || bus.balance.abs() > 1e-4
            || bus.mute
            || bus.solo
            || !bus.fx_slots.is_empty()
            || has_nonzero_nonmaster_send;
        if keep_empty || non_default {
            active.insert(bus.source_index);
        }
    }

    // Transitively keep destinations of active non-zero audio sends.
    loop {
        let mut added = Vec::new();
        for &idx in &active {
            if let Some(bus) = raw_by_idx.get(&idx) {
                for send in &bus.sends {
                    if !send.sidechain
                        && send.ratio > 0.0
                        && !active.contains(&send.target_bus_index)
                    {
                        added.push(send.target_bus_index);
                    }
                }
            }
        }
        if added.is_empty() {
            break;
        }
        for idx in added {
            active.insert(idx);
        }
    }

    active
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
