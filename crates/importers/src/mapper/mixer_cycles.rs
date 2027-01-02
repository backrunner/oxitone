//! Breaking routing loops so the imported mixer is a valid DAG.

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::wire::MixerChannelSpec;

use crate::diagnostics::DiagnosticCollector;

/// Deterministically break any send/sidechain cycles so the resulting mixer graph is a valid DAG.
pub(super) fn break_mixer_cycles(
    buses: &mut [MixerChannelSpec],
    diagnostics: &mut DiagnosticCollector,
) {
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
