//! Emits `src/mix.ts` (mixer buses, master settings, OXP & VST3 inserts, sends, sidechains).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oxitone_core::wire::MixerChannelSpec;

use super::identifiers::{ts_string, IdentifierScope};
use super::ts_effects::{
    effect_kind_for_plugin_id, format_effect_expr, format_vst3_config_expr,
    format_vst3_register_stmt,
};
use crate::ir::timing::format_f64_ts;
use crate::mapper::mixer_graph::{TsMixerInsert, MASTER_ID};
use crate::mapper::MappedProject;

/// Variable names assigned to each Oxitone mixer bus ID.
pub struct MixEmitPlan {
    pub source: String,
    pub bus_vars: BTreeMap<String, String>,
    pub is_async: bool,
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

    let mut uses_effect = false;
    let mut uses_effect_plugin = false;
    let mut is_async = false;
    let mut uses_read_file = false;
    for bus in &mapped.snapshot.mixer_channels {
        if let Some(ts_list) = mapped.mixer_ts_inserts.get(&bus.id) {
            for item in ts_list {
                match item {
                    TsMixerInsert::Portable(fx) => {
                        if effect_kind_for_plugin_id(&fx.plugin_id).is_some() {
                            uses_effect = true;
                        } else {
                            uses_effect_plugin = true;
                        }
                    }
                    TsMixerInsert::Vst3 { binding, .. } => {
                        is_async = true;
                        if binding.state_asset_rel.is_some() {
                            uses_read_file = true;
                        }
                    }
                }
            }
        } else {
            for fx in &bus.inserts {
                if effect_kind_for_plugin_id(&fx.plugin_id).is_some() {
                    uses_effect = true;
                } else {
                    uses_effect_plugin = true;
                }
            }
        }
    }

    let mut value_imports = Vec::new();
    if uses_effect {
        value_imports.push("effect");
    }
    if uses_effect_plugin {
        value_imports.push("effectPlugin");
    }

    let mut out = String::new();
    if uses_read_file {
        out.push_str("import { readFileSync } from \"node:fs\";\n");
    }
    if value_imports.is_empty() {
        out.push_str("import type { MixerChannel, Project } from \"oxitone\";\n");
    } else {
        let _ = writeln!(
            out,
            "import {{ {}, type MixerChannel, type Project }} from \"oxitone\";",
            value_imports.join(", ")
        );
    }
    if is_async {
        out.push_str("import { registerVst3Plugin, vst3Config } from \"oxitone/vst3\";\n");
    }
    out.push('\n');

    out.push_str("export interface ProjectMix {\n");
    out.push_str("  master: MixerChannel;\n");
    for bus in &mapped.snapshot.mixer_channels {
        if bus.id != MASTER_ID {
            let var = &bus_vars[&bus.id];
            let _ = writeln!(out, "  {var}: MixerChannel;");
        }
    }
    out.push_str("}\n\n");
    if is_async {
        out.push_str("export async function createMix(project: Project): Promise<ProjectMix> {\n");
    } else {
        out.push_str("export function createMix(project: Project): ProjectMix {\n");
    }
    out.push_str("  const master = project.master;\n");

    let mut vst3_regs: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut vst3_seq = 1usize;
    if let Some(master) = mapped
        .snapshot
        .mixer_channels
        .iter()
        .find(|b| b.id == MASTER_ID)
    {
        write_master_props(&mut out, master, mapped, &mut vst3_regs, &mut vst3_seq);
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

        let insert_exprs =
            collect_bus_insert_exprs(&mut out, bus, mapped, &mut vst3_regs, &mut vst3_seq);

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
        if !insert_exprs.is_empty() {
            opts.push(format!("inserts: [{}]", insert_exprs.join(", ")));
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
        is_async,
    }
}

fn write_master_props(
    out: &mut String,
    master: &MixerChannelSpec,
    mapped: &MappedProject,
    vst3_regs: &mut BTreeMap<(String, String), String>,
    vst3_seq: &mut usize,
) {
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
    for expr in collect_bus_insert_exprs(out, master, mapped, vst3_regs, vst3_seq) {
        let _ = writeln!(out, "  master.addEffect({expr});");
    }
}

fn collect_bus_insert_exprs(
    out: &mut String,
    bus: &MixerChannelSpec,
    mapped: &MappedProject,
    vst3_regs: &mut BTreeMap<(String, String), String>,
    vst3_seq: &mut usize,
) -> Vec<String> {
    let Some(ts_list) = mapped.mixer_ts_inserts.get(&bus.id) else {
        return bus.inserts.iter().map(format_effect_expr).collect();
    };
    let mut exprs = Vec::with_capacity(ts_list.len());
    for item in ts_list {
        match item {
            TsMixerInsert::Portable(fx) => exprs.push(format_effect_expr(fx)),
            TsMixerInsert::Vst3 {
                binding,
                mix,
                bypass,
            } => {
                let key = (binding.bundle_path.clone(), binding.class_id.clone());
                let reg_var = if let Some(existing) = vst3_regs.get(&key) {
                    existing.clone()
                } else {
                    let name = format!("vst3Fx{}", *vst3_seq);
                    *vst3_seq += 1;
                    let _ = writeln!(out, "  {}", format_vst3_register_stmt(&name, binding));
                    vst3_regs.insert(key, name.clone());
                    name
                };
                exprs.push(format_vst3_config_expr(&reg_var, binding, *mix, *bypass));
            }
        }
    }
    exprs
}
