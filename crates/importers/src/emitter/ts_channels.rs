//! Emits `src/channels.ts` (portable Sample references and OXP / VST3 Channel definitions).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oxitone_core::wire::SampleFormat;

use super::identifiers::{ts_string, IdentifierScope};
use super::ts_effects::{format_vst3_config_expr, format_vst3_register_stmt};
use super::ts_instruments::format_instrument_expr;
use crate::ir::timing::{format_beat_ts, format_f64_ts};
use crate::mapper::MappedProject;

/// Generated `src/channels.ts` source and identifier lookup tables.
pub struct ChannelsEmitPlan {
    pub source: String,
    pub sample_vars: BTreeMap<String, String>,
    pub channel_vars: BTreeMap<String, String>,
    pub is_async: bool,
}

pub fn render_channels_ts(
    mapped: &MappedProject,
    bus_vars: &BTreeMap<String, String>,
) -> ChannelsEmitPlan {
    let mut sample_scope = IdentifierScope::new();
    let mut channel_scope = IdentifierScope::new();
    let mut sample_vars = BTreeMap::new();
    let mut channel_vars = BTreeMap::new();

    for sample in &mapped.snapshot.samples {
        let label = mapped
            .sample_labels
            .get(&sample.id)
            .map(String::as_str)
            .unwrap_or("sample");
        sample_vars.insert(sample.id.clone(), sample_scope.alloc(label, "sample"));
    }
    for ch in &mapped.snapshot.channels {
        let label = ch.name.as_deref().unwrap_or("channel");
        channel_vars.insert(ch.id.clone(), channel_scope.alloc(label, "channel"));
    }

    let is_async = !mapped.channel_vst3_bindings.is_empty();
    let uses_read_file = mapped
        .channel_vst3_bindings
        .values()
        .any(|b| b.state_asset_rel.is_some());
    let mut uses_sampler = false;
    let mut uses_wavetable = false;
    let mut uses_additive = false;
    let mut uses_noise = false;
    let mut uses_inst_plugin = false;

    for ch in &mapped.snapshot.channels {
        if mapped.channel_vst3_bindings.contains_key(&ch.id) {
            continue;
        }
        match ch.instrument.plugin_id.as_str() {
            "oxitone.sampler" => uses_sampler = true,
            "oxitone.wavetable" => uses_wavetable = true,
            "oxitone.additive" => uses_additive = true,
            "oxitone.noise" => uses_noise = true,
            _ => uses_inst_plugin = true,
        }
    }

    let mut value_imports = Vec::new();
    if uses_additive {
        value_imports.push("additive");
    }
    if uses_inst_plugin {
        value_imports.push("instrumentPlugin");
    }
    if uses_noise {
        value_imports.push("noise");
    }
    if uses_sampler {
        value_imports.push("sampler");
    }
    if uses_wavetable {
        value_imports.push("wavetable");
    }

    let mut out = String::new();
    if uses_read_file {
        out.push_str("import { readFileSync } from \"node:fs\";\n");
    }
    if value_imports.is_empty() {
        out.push_str("import type { Channel, Project, Sample } from \"oxitone\";\n");
    } else {
        let _ = writeln!(
            out,
            "import {{ {}, type Channel, type Project, type Sample }} from \"oxitone\";",
            value_imports.join(", ")
        );
    }
    if is_async {
        out.push_str("import { registerVst3Plugin, vst3Config } from \"oxitone/vst3\";\n");
    }
    out.push_str("import type { ProjectMix } from \"./mix.js\";\n\n");

    out.push_str("export interface ProjectSamples {\n");
    for sample in &mapped.snapshot.samples {
        let _ = writeln!(out, "  {}: Sample;", sample_vars[&sample.id]);
    }
    out.push_str("}\n\nexport interface ProjectChannels {\n");
    for ch in &mapped.snapshot.channels {
        let _ = writeln!(out, "  {}: Channel;", channel_vars[&ch.id]);
    }
    out.push_str("}\n\n");
    if is_async {
        out.push_str(
            "export async function createChannels(\n  project: Project,\n  mix: ProjectMix,\n): Promise<{ samples: ProjectSamples; channels: ProjectChannels }> {\n",
        );
    } else {
        out.push_str(
            "export function createChannels(\n  project: Project,\n  mix: ProjectMix,\n): { samples: ProjectSamples; channels: ProjectChannels } {\n",
        );
    }
    if mapped.snapshot.channels.is_empty() {
        out.push_str("  void mix;\n");
    }
    if mapped.snapshot.samples.is_empty() && mapped.snapshot.channels.is_empty() {
        out.push_str("  void project;\n");
    }

    for sample in &mapped.snapshot.samples {
        let var = &sample_vars[&sample.id];
        let fmt = sample_format_str(sample.format);
        let musical_length = sample
            .musical_length_beats
            .map_or_else(String::new, |beats| {
                format!("    musicalLengthBeats: {},\n", format_beat_ts(beats))
            });
        let _ = writeln!(
            out,
            "  const {var} = project.addSample({{\n    assetUri: {},\n    sha256: {},\n    format: {},\n    sampleRate: {},\n    channels: {},\n    frames: {},\n{musical_length}  }});",
            ts_string(&sample.asset_uri),
            ts_string(&sample.sha256),
            ts_string(fmt),
            sample.sample_rate,
            sample.channels,
            sample.frames,
        );
    }

    let mut vst3_regs: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut vst3_seq = 1usize;
    for ch in &mapped.snapshot.channels {
        let var = &channel_vars[&ch.id];
        if let Some(comment) = mapped.channel_comments.get(&ch.id) {
            let _ = writeln!(out, "  // {comment}");
        }
        let instrument_expr = if let Some(binding) = mapped.channel_vst3_bindings.get(&ch.id) {
            let reg_key = (binding.bundle_path.clone(), binding.class_id.clone());
            let reg_var = if let Some(existing) = vst3_regs.get(&reg_key) {
                existing.clone()
            } else {
                let name = format!("vst3Inst{vst3_seq}");
                vst3_seq += 1;
                let _ = writeln!(out, "  {}", format_vst3_register_stmt(&name, binding));
                vst3_regs.insert(reg_key, name.clone());
                name
            };
            format_vst3_config_expr(&reg_var, binding, None, None)
        } else {
            format_instrument_expr(&ch.instrument, &sample_vars)
        };
        let bus_var = bus_vars
            .get(&ch.mixer_channel_id)
            .map(String::as_str)
            .unwrap_or("master");
        let mut opts = Vec::new();
        if let Some(name) = &ch.name {
            opts.push(format!("name: {}", ts_string(name)));
        }
        opts.push(format!("instrument: {instrument_expr}"));
        if (ch.level - 1.0).abs() > 1e-6 {
            opts.push(format!("level: {}", format_f64_ts(ch.level)));
        }
        if ch.pan.abs() > 1e-6 {
            opts.push(format!("pan: {}", format_f64_ts(ch.pan)));
        }
        opts.push(format!("mixerChannelId: mix.{bus_var}.id"));
        if ch.mute == Some(true) {
            opts.push("mute: true".to_string());
        }
        let _ = writeln!(
            out,
            "  const {var} = project.addChannel({{\n    {},\n  }});",
            opts.join(",\n    ")
        );
    }

    out.push_str("\n  return {\n    samples: {\n");
    for sample in &mapped.snapshot.samples {
        let _ = writeln!(out, "      {},", sample_vars[&sample.id]);
    }
    out.push_str("    },\n    channels: {\n");
    for ch in &mapped.snapshot.channels {
        let _ = writeln!(out, "      {},", channel_vars[&ch.id]);
    }
    out.push_str("    },\n  };\n}\n");

    ChannelsEmitPlan {
        source: out,
        sample_vars,
        channel_vars,
        is_async,
    }
}

fn sample_format_str(fmt: SampleFormat) -> &'static str {
    match fmt {
        SampleFormat::Wav => "wav",
        SampleFormat::Aiff => "aiff",
        SampleFormat::Flac => "flac",
        SampleFormat::Mp3 => "mp3",
        SampleFormat::Mp4 => "mp4",
        SampleFormat::M4a => "m4a",
        SampleFormat::Aac => "aac",
        SampleFormat::Ogg => "ogg",
    }
}
