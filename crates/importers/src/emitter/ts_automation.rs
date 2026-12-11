//! Emits `src/automation.ts` (Playlist AutomationLanes and AutomationClips).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oxitone_core::wire::{AutomationCombine, AutomationSourceSpec, AutomationTarget, Curve};

use super::identifiers::{ts_string, IdentifierScope};
use crate::ir::timing::{format_beat_ts, format_f64_ts};
use crate::mapper::MappedProject;

pub fn render_automation_ts(
    mapped: &MappedProject,
    bus_vars: &BTreeMap<String, String>,
    channel_vars: &BTreeMap<String, String>,
    track_vars: &BTreeMap<String, String>,
) -> String {
    let has_lanes = !mapped.snapshot.automation.is_empty();
    let mut out = String::new();
    if has_lanes {
        out.push_str("import { createAutomationNamespace, type Project } from \"oxitone\";\n");
    } else {
        out.push_str("import type { Project } from \"oxitone\";\n");
    }
    out.push_str("import type { ProjectMix } from \"./mix.js\";\n");
    out.push_str("import type { ProjectChannels } from \"./channels.js\";\n");
    out.push_str("import type { ProjectTracks } from \"./arrangement.js\";\n\n");
    out.push_str(
        "export function createAutomation(\n  project: Project,\n  mix: ProjectMix,\n  channels: ProjectChannels,\n  tracks: ProjectTracks,\n): void {\n",
    );

    if !has_lanes {
        out.push_str("  void project;\n  void mix;\n  void channels;\n  void tracks;\n}\n");
        return out;
    }

    out.push_str("  const automation = createAutomationNamespace();\n");
    let mut scope = IdentifierScope::new();
    let mut lane_vars = BTreeMap::new();
    let mut uses_mix = false;
    let mut uses_channels = false;

    for lane in &mapped.snapshot.automation {
        let label = mapped
            .automation_names
            .get(&lane.id)
            .map(String::as_str)
            .unwrap_or("lane");
        let var = scope.alloc(label, "lane");
        let Some((entity_expr, kind_used)) =
            resolve_entity_expr(&lane.target, &mapped.snapshot.id, bus_vars, channel_vars)
        else {
            continue;
        };
        if kind_used == "mix" {
            uses_mix = true;
        } else if kind_used == "channels" {
            uses_channels = true;
        }
        let param = rewrite_parameter_id(&lane.target.parameter_id, bus_vars);
        let source_expr = format_source_ts(&lane.source);

        let mut opts = vec!["playback: \"playlist\"".to_string()];
        if let Some(combine) = lane.combine {
            let c = match combine {
                AutomationCombine::Replace => "replace",
                AutomationCombine::Add => "add",
                AutomationCombine::Multiply => "multiply",
                AutomationCombine::Max => "max",
            };
            opts.push(format!("combine: {}", ts_string(c)));
        }
        if let Some(priority) = lane.priority {
            opts.push(format!("priority: {priority}"));
        }

        let _ = writeln!(
            out,
            "  const {var} = project.addAutomationLane(\n    {{ entityId: {entity_expr}, parameterId: {param} }},\n    {source_expr},\n    {{ {} }},\n  );",
            opts.join(", ")
        );
        lane_vars.insert(lane.id.clone(), var);
    }

    if !uses_mix {
        out.push_str("  void mix;\n");
    }
    if !uses_channels {
        out.push_str("  void channels;\n");
    }

    if let Some(clips) = &mapped.snapshot.automation_clips {
        for (idx, clip) in clips.iter().enumerate() {
            let Some(lane_var) = lane_vars.get(&clip.lane_id) else {
                continue;
            };
            let Some(track_var) = track_vars.get(&clip.track_id) else {
                continue;
            };
            let start = format_beat_ts(clip.start_beat);
            let dur = clip
                .duration_beats
                .map(format_beat_ts)
                .unwrap_or_else(|| "4".to_string());
            let needs_var = clip.source_offset_beats.is_some() || clip.enabled == Some(false);
            if needs_var {
                let cvar = format!("autoClip{}", idx + 1);
                let _ = writeln!(
                    out,
                    "  const {cvar} = project.createAutomationClip({lane_var}, tracks.{track_var}, {start}, {dur});"
                );
                if let Some(off) = clip.source_offset_beats {
                    let _ = writeln!(out, "  {cvar}.sourceOffsetBeats = {};", format_beat_ts(off));
                }
                if clip.enabled == Some(false) {
                    let _ = writeln!(out, "  {cvar}.enabled = false;");
                }
            } else {
                let _ = writeln!(
                    out,
                    "  project.createAutomationClip({lane_var}, tracks.{track_var}, {start}, {dur});"
                );
            }
        }
    }

    out.push_str("}\n");
    out
}

fn resolve_entity_expr(
    target: &AutomationTarget,
    project_id: &str,
    bus_vars: &BTreeMap<String, String>,
    channel_vars: &BTreeMap<String, String>,
) -> Option<(String, &'static str)> {
    if target.entity_id == project_id {
        return Some(("project.id".to_string(), "project"));
    }
    if let Some(var) = channel_vars.get(&target.entity_id) {
        return Some((format!("channels.{var}.id"), "channels"));
    }
    if let Some(var) = bus_vars.get(&target.entity_id) {
        return Some((format!("mix.{var}.id"), "mix"));
    }
    None
}

fn rewrite_parameter_id(param_id: &str, bus_vars: &BTreeMap<String, String>) -> String {
    if let Some(rest) = param_id.strip_prefix("send.") {
        if let Some(dest_id) = rest.strip_suffix(".ratio") {
            if let Some(bus_var) = bus_vars.get(dest_id) {
                return format!("`send.${{mix.{bus_var}.id}}.ratio`");
            }
        }
    }
    ts_string(param_id)
}

fn format_source_ts(source: &AutomationSourceSpec) -> String {
    match source {
        AutomationSourceSpec::Constant { value } => {
            format!("automation.constant({})", format_f64_ts(*value))
        }
        AutomationSourceSpec::Curve { points, .. } => {
            let mut items = Vec::with_capacity(points.len());
            for pt in points {
                let curve_part = match pt.curve {
                    Some(Curve::Step {}) => ", curve: { kind: \"step\" }".to_string(),
                    Some(Curve::Smooth {}) => ", curve: { kind: \"smooth\" }".to_string(),
                    Some(Curve::Exponential {}) => ", curve: { kind: \"exponential\" }".to_string(),
                    Some(Curve::Bezier { out, r#in }) => format!(
                        ", curve: {{ kind: \"bezier\", out: [{}, {}], in: [{}, {}] }}",
                        format_f64_ts(out[0]),
                        format_f64_ts(out[1]),
                        format_f64_ts(r#in[0]),
                        format_f64_ts(r#in[1]),
                    ),
                    Some(Curve::Linear {}) | None => String::new(),
                };
                items.push(format!(
                    "{{ beat: {}, value: {}{} }}",
                    format_beat_ts(pt.beat),
                    format_f64_ts(pt.value),
                    curve_part
                ));
            }
            format!(
                "automation.curve([\n      {},\n    ])",
                items.join(",\n      ")
            )
        }
        _ => "automation.constant(0.5)".to_string(),
    }
}
