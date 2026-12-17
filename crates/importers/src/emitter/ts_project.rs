//! Emits `oxitone.json` and `src/song.ts`, writing the complete modular TypeScript project.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use oxitone_core::OxitoneError;

use super::fs_atomic::write_text_atomic;
use super::identifiers::ts_string;
use super::ts_arrangement::render_arrangement_ts;
use super::ts_automation::render_automation_ts;
use super::ts_channels::render_channels_ts;
use super::ts_mix::render_mix_ts;
use super::ts_patterns::render_patterns_ts;
use crate::ir::timing::{format_beat_ts, format_f64_ts};
use crate::mapper::MappedProject;

/// Write an editable, `oxitone daw`-ready TypeScript project into `output_dir`.
/// Returns the path to `src/song.ts`.
pub fn emit_ts_project(mapped: &MappedProject, output_dir: &Path) -> Result<PathBuf, OxitoneError> {
    let manifest_json = "{\n  \"formatVersion\": 1,\n  \"entry\": \"src/song.ts\",\n  \"sourceRoots\": [\"src\"]\n}\n";
    write_text_atomic(&output_dir.join("oxitone.json"), manifest_json)?;

    let mix_plan = render_mix_ts(mapped);
    let ch_plan = render_channels_ts(mapped, &mix_plan.bus_vars);
    let pat_plan = render_patterns_ts(mapped, &ch_plan.channel_vars);
    let arr_plan = render_arrangement_ts(
        mapped,
        &ch_plan.channel_vars,
        &ch_plan.sample_vars,
        &pat_plan.pattern_vars,
    );
    let auto_src = render_automation_ts(
        mapped,
        &mix_plan.bus_vars,
        &ch_plan.channel_vars,
        &arr_plan.track_vars,
    );

    let has_composite = mapped.snapshot.patterns.iter().any(|p| p.parts.is_some());
    let song_src = render_song_ts(mapped, has_composite, mix_plan.is_async, ch_plan.is_async);

    let src_dir = output_dir.join("src");
    let patterns_dir = src_dir.join("patterns");
    write_text_atomic(&src_dir.join("mix.ts"), &mix_plan.source)?;
    write_text_atomic(&src_dir.join("channels.ts"), &ch_plan.source)?;
    for (filename, content) in &pat_plan.files {
        write_text_atomic(&patterns_dir.join(filename), content)?;
    }
    write_text_atomic(&patterns_dir.join("index.ts"), &pat_plan.index_source)?;
    write_text_atomic(&src_dir.join("arrangement.ts"), &arr_plan.source)?;
    write_text_atomic(&src_dir.join("automation.ts"), &auto_src)?;

    let entry = src_dir.join("song.ts");
    write_text_atomic(&entry, &song_src)?;
    Ok(entry)
}

fn render_song_ts(
    mapped: &MappedProject,
    has_composite_patterns: bool,
    mix_async: bool,
    channels_async: bool,
) -> String {
    let snap = &mapped.snapshot;
    let bpm = snap.tempo_map.first().map_or(130.0, |t| t.bpm);
    let (ts_num, ts_den) = snap
        .time_signature_map
        .first()
        .map_or((4, 4), |s| (s.numerator, s.denominator));
    let is_async = mix_async || channels_async;

    let mut out = String::new();
    out.push_str("import { Project } from \"oxitone\";\n");
    out.push_str("import { createMix } from \"./mix.js\";\n");
    out.push_str("import { createChannels } from \"./channels.js\";\n");
    out.push_str("import { createPatterns } from \"./patterns/index.js\";\n");
    out.push_str("import { arrangeProject } from \"./arrangement.js\";\n");
    out.push_str("import { createAutomation } from \"./automation.js\";\n\n");

    if is_async {
        out.push_str("export async function createProject(): Promise<Project> {\n");
    } else {
        out.push_str("export function createProject(): Project {\n");
    }
    let mut proj_opts = Vec::new();
    if let Some(name) = &snap.name {
        proj_opts.push(format!("name: {}", ts_string(name)));
    }
    if snap.sample_rate != 48_000 {
        proj_opts.push(format!("sampleRate: {}", snap.sample_rate));
    }
    proj_opts.push(format!("seed: {}", snap.seed));
    let _ = writeln!(
        out,
        "  const project = new Project({{ {} }});",
        proj_opts.join(", ")
    );
    let _ = writeln!(out, "  project.setTempo({});", format_f64_ts(bpm));
    if (ts_num, ts_den) != (4, 4) {
        let _ = writeln!(out, "  project.setTimeSignature({ts_num}, {ts_den});");
    }
    for marker in &snap.markers {
        let label = marker.name.as_deref().unwrap_or("Marker");
        let _ = writeln!(
            out,
            "  project.addMarker({}, {});",
            ts_string(label),
            format_beat_ts(marker.start_beat)
        );
    }

    if mix_async {
        out.push_str("\n  const mix = await createMix(project);\n");
    } else {
        out.push_str("\n  const mix = createMix(project);\n");
    }
    if channels_async {
        out.push_str("  const { samples, channels } = await createChannels(project, mix);\n");
    } else {
        out.push_str("  const { samples, channels } = createChannels(project, mix);\n");
    }
    if has_composite_patterns {
        out.push_str("  const patterns = createPatterns(channels);\n");
    } else {
        out.push_str("  const patterns = createPatterns();\n");
    }
    out.push_str("  const tracks = arrangeProject(project, channels, samples, patterns);\n");
    out.push_str("  createAutomation(project, mix, channels, tracks);\n");
    out.push_str("  return project;\n}\n\nexport default createProject;\n");
    out
}
