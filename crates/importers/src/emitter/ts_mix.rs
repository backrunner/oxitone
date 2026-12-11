//! Emits `src/mix.ts` (mixer buses, master settings, sends, sidechains, FX placeholder notes).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oxitone_core::wire::MixerChannelSpec;

use super::identifiers::{ts_string, IdentifierScope};
use crate::ir::timing::format_f64_ts;
use crate::mapper::mixer_graph::MASTER_ID;
use crate::mapper::MappedProject;

/// Variable names assigned to each Oxitone mixer bus ID.
pub struct MixEmitPlan {
    pub source: String,
    pub bus_vars: BTreeMap<String, String>,
}

pub fn render_mix_ts(mapped: &MappedProject) -> MixEmitPlan {
    let mut scope = IdentifierScope::new();
    let mut bus_vars = BTreeMap::new();
    bus_vars.insert(MASTER_ID.to_string(), "master".to_string());

    for bus in &mapped.snapshot.mixer_channels {
        if bus.id == MASTER_ID {
            continue;
        }
        let label = bus.name.as_deref().unwrap_or("insert");
        let var = scope.alloc(label, "bus");
        bus_vars.insert(bus.id.clone(), var);
    }

    let mut out = String::new();
    out.push_str("import type { MixerChannel, Project } from \"oxitone\";\n\n");
    out.push_str("export interface ProjectMix {\n");
    out.push_str("  master: MixerChannel;\n");
    for bus in &mapped.snapshot.mixer_channels {
        if bus.id != MASTER_ID {
            let var = &bus_vars[&bus.id];
            let _ = writeln!(out, "  {var}: MixerChannel;");
        }
    }
    out.push_str("}\n\n");
    out.push_str("export function createMix(project: Project): ProjectMix {\n");
    out.push_str("  const master = project.master;\n");

    if let Some(master) = mapped
        .snapshot
        .mixer_channels
        .iter()
        .find(|b| b.id == MASTER_ID)
    {
        write_master_props(&mut out, master, mapped);
    }

    for bus in &mapped.snapshot.mixer_channels {
        if bus.id == MASTER_ID {
            continue;
        }
        let var = &bus_vars[&bus.id];
        if let Some(fx_list) = mapped.mixer_fx_notes.get(&bus.id) {
            for fx in fx_list {
                let label = fx.display_name.as_deref().unwrap_or(&fx.plugin_name);
                let _ = writeln!(
                    out,
                    "  // Unmapped source FX slot {}: {} (plugin: {})",
                    fx.slot_index, label, fx.plugin_name
                );
            }
        }
        let mut opts = Vec::new();
        if let Some(name) = &bus.name {
            opts.push(format!("name: {}", ts_string(name)));
        }
        if (bus.level - 1.0).abs() > 1e-6 {
            opts.push(format!("level: {}", format_f64_ts(bus.level)));
        }
        if bus.balance.abs() > 1e-6 {
            opts.push(format!("balance: {}", format_f64_ts(bus.balance)));
        }
        if let Some(msr) = bus.master_send_ratio {
            if (msr - 1.0).abs() > 1e-6 {
                opts.push(format!("masterSendRatio: {}", format_f64_ts(msr)));
            }
        }
        if bus.mute == Some(true) {
            opts.push("mute: true".to_string());
        }
        if bus.solo == Some(true) {
            opts.push("solo: true".to_string());
        }
        let _ = writeln!(
            out,
            "  const {var} = project.addMixerChannel({{ {} }});",
            opts.join(", ")
        );
    }

    // Emit inter-bus sends & sidechain routes after all buses are constructed.
    for bus in &mapped.snapshot.mixer_channels {
        if bus.id == MASTER_ID || bus.sends.is_empty() {
            continue;
        }
        let src_var = &bus_vars[&bus.id];
        for send in &bus.sends {
            let Some(dst_var) = bus_vars.get(&send.destination_id) else {
                continue;
            };
            let mut opts = vec![format!("ratio: {}", format_f64_ts(send.ratio))];
            if send.sidechain == Some(true) {
                opts.push("sidechain: true".to_string());
            }
            if send.pre_fader == Some(true) {
                opts.push("preFader: true".to_string());
            }
            let _ = writeln!(
                out,
                "  {src_var}.send({dst_var}, {{ {} }});",
                opts.join(", ")
            );
        }
    }

    out.push_str("\n  return {\n    master,\n");
    for bus in &mapped.snapshot.mixer_channels {
        if bus.id != MASTER_ID {
            let var = &bus_vars[&bus.id];
            let _ = writeln!(out, "    {var},");
        }
    }
    out.push_str("  };\n}\n");

    MixEmitPlan {
        source: out,
        bus_vars,
    }
}

fn write_master_props(out: &mut String, master: &MixerChannelSpec, mapped: &MappedProject) {
    if let Some(fx_list) = mapped.mixer_fx_notes.get(MASTER_ID) {
        for fx in fx_list {
            let label = fx.display_name.as_deref().unwrap_or(&fx.plugin_name);
            let _ = writeln!(
                out,
                "  // Unmapped source Master FX slot {}: {} (plugin: {})",
                fx.slot_index, label, fx.plugin_name
            );
        }
    }
    if (master.level - 1.0).abs() > 1e-6 {
        let _ = writeln!(out, "  master.level = {};", format_f64_ts(master.level));
    }
    if master.balance.abs() > 1e-6 {
        let _ = writeln!(out, "  master.balance = {};", format_f64_ts(master.balance));
    }
    if master.mute == Some(true) {
        out.push_str("  master.mute = true;\n");
    }
}
