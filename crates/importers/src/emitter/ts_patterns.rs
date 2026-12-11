//! Emits `src/patterns/pat-NNN-<slug>.ts` and `src/patterns/index.ts`.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use oxitone_core::wire::{NoteSpec, PatternSpec};

use super::identifiers::{to_file_slug, ts_string, IdentifierScope};
use crate::ir::timing::{format_beat_ts, format_f64_ts};
use crate::mapper::MappedProject;

/// Generated pattern modules + root pattern identifier table.
pub struct PatternsEmitPlan {
    /// Relative path under `src/patterns/` (e.g., `"pat-001-lead.ts"`) -> file contents.
    pub files: BTreeMap<String, String>,
    pub index_source: String,
    /// Oxitone root pattern ID -> exported property name on `ProjectPatterns`.
    pub pattern_vars: BTreeMap<String, String>,
}

pub fn render_patterns_ts(
    mapped: &MappedProject,
    channel_vars: &BTreeMap<String, String>,
) -> PatternsEmitPlan {
    let by_id: BTreeMap<&str, &PatternSpec> = mapped
        .snapshot
        .patterns
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();

    let referenced_leaves: HashSet<&str> = mapped
        .snapshot
        .patterns
        .iter()
        .filter_map(|p| p.parts.as_ref())
        .flat_map(|parts| parts.iter().map(|part| part.pattern_id.as_str()))
        .collect();

    let roots: Vec<&PatternSpec> = mapped
        .snapshot
        .patterns
        .iter()
        .filter(|p| !referenced_leaves.contains(p.id.as_str()))
        .collect();

    let mut scope = IdentifierScope::new();
    let mut pattern_vars = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut exports: Vec<(String, String, bool)> = Vec::new();

    for (idx, root) in roots.iter().enumerate() {
        let label = root.name.as_deref().unwrap_or("pattern");
        let var = scope.alloc(label, "pattern");
        pattern_vars.insert(root.id.clone(), var.clone());

        let slug = to_file_slug(label, "pattern");
        let file_name = format!("pat-{:03}-{slug}.ts", idx + 1);
        let is_composite = root.parts.is_some();
        let src = render_single_pattern_file(root, &var, &by_id, channel_vars);
        files.insert(file_name.clone(), src);
        exports.push((var, file_name, is_composite));
    }

    let mut index = String::new();
    index.push_str("import type { Pattern } from \"oxitone\";\n");
    if exports.iter().any(|(_, _, comp)| *comp) {
        index.push_str("import type { ProjectChannels } from \"../channels.js\";\n");
    }
    for (var, file_name, _) in &exports {
        let import_path = file_name.trim_end_matches(".ts");
        let _ = writeln!(
            index,
            "import {{ build_{var} }} from \"./{import_path}.js\";"
        );
    }
    index.push_str("\nexport interface ProjectPatterns {\n");
    for (var, _, _) in &exports {
        let _ = writeln!(index, "  {var}: Pattern;");
    }
    index.push_str("}\n\n");
    if exports.iter().any(|(_, _, comp)| *comp) {
        index.push_str(
            "export function createPatterns(channels: ProjectChannels): ProjectPatterns {\n",
        );
    } else {
        index.push_str("export function createPatterns(): ProjectPatterns {\n");
    }
    index.push_str("  return {\n");
    for (var, _, is_comp) in &exports {
        if *is_comp {
            let _ = writeln!(index, "    {var}: build_{var}(channels),");
        } else {
            let _ = writeln!(index, "    {var}: build_{var}(),");
        }
    }
    index.push_str("  };\n}\n");

    PatternsEmitPlan {
        files,
        index_source: index,
        pattern_vars,
    }
}

fn render_single_pattern_file(
    root: &PatternSpec,
    var: &str,
    by_id: &BTreeMap<&str, &PatternSpec>,
    channel_vars: &BTreeMap<String, String>,
) -> String {
    let mut out = String::new();
    out.push_str("import { Pattern } from \"oxitone\";\n");
    if let Some(parts) = &root.parts {
        out.push_str("import type { ProjectChannels } from \"../channels.js\";\n\n");
        let _ = writeln!(
            out,
            "export function build_{var}(channels: ProjectChannels): Pattern {{"
        );
        let mut part_entries = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let leaf = by_id.get(part.pattern_id.as_str()).copied();
            let ch_var = channel_vars
                .get(&part.channel_id)
                .map(String::as_str)
                .unwrap_or("channel");
            let leaf_var = format!("part{}", i + 1);
            if let Some(leaf_spec) = leaf {
                write_leaf_pattern(&mut out, &leaf_var, leaf_spec);
                part_entries.push(format!(
                    "    {{ channelId: channels.{ch_var}.id, pattern: {leaf_var} }},"
                ));
            }
        }
        let _ = writeln!(out, "  return new Pattern({{");
        if let Some(name) = &root.name {
            let _ = writeln!(out, "    name: {},", ts_string(name));
        }
        let _ = writeln!(
            out,
            "    lengthBeats: {},",
            format_beat_ts(root.length_beats)
        );
        out.push_str("    parts: [\n");
        for entry in part_entries {
            let _ = writeln!(out, "{entry}");
        }
        out.push_str("    ],\n  });\n}\n");
    } else {
        out.push('\n');
        let _ = writeln!(out, "export function build_{var}(): Pattern {{");
        write_leaf_pattern(&mut out, "pattern", root);
        out.push_str("  return pattern;\n}\n");
    }
    out
}

fn write_leaf_pattern(out: &mut String, var: &str, spec: &PatternSpec) {
    let _ = writeln!(out, "  const {var} = new Pattern({{");
    if let Some(name) = &spec.name {
        let _ = writeln!(out, "    name: {},", ts_string(name));
    }
    let _ = writeln!(
        out,
        "    lengthBeats: {},",
        format_beat_ts(spec.length_beats)
    );
    if spec.notes.is_empty() {
        out.push_str("    notes: [],\n  });\n");
        return;
    }
    out.push_str("    notes: [\n");
    for note in &spec.notes {
        write_note_line(out, note);
    }
    out.push_str("    ],\n  });\n");
}

fn write_note_line(out: &mut String, note: &NoteSpec) {
    let mut fields = vec![
        format!("pitch: {}", note.pitch),
        format!("start: {}", format_beat_ts(note.start)),
        format!("duration: {}", format_beat_ts(note.duration)),
        format!("velocity: {}", format_f64_ts(note.velocity)),
    ];
    if let Some(off) = note.off_velocity {
        fields.push(format!("offVelocity: {}", format_f64_ts(off)));
    }
    let _ = writeln!(out, "      {{ {} }},", fields.join(", "));
}
