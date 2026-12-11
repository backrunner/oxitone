//! Emits `src/channels.ts` (portable Sample references and Channel/Instrument definitions).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oxitone_core::wire::SampleFormat;

use super::identifiers::{ts_string, IdentifierScope};
use crate::ir::timing::format_f64_ts;
use crate::mapper::MappedProject;

/// Generated `src/channels.ts` source and identifier lookup tables.
pub struct ChannelsEmitPlan {
    pub source: String,
    pub sample_vars: BTreeMap<String, String>,
    pub channel_vars: BTreeMap<String, String>,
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

    let uses_sampler = mapped
        .snapshot
        .channels
        .iter()
        .any(|c| c.instrument.plugin_id == "oxitone.sampler");
    let uses_wavetable = mapped
        .snapshot
        .channels
        .iter()
        .any(|c| c.instrument.plugin_id == "oxitone.wavetable");

    let mut value_imports = Vec::new();
    if uses_sampler {
        value_imports.push("sampler");
    }
    if uses_wavetable {
        value_imports.push("wavetable");
    }

    let mut out = String::new();
    if value_imports.is_empty() {
        out.push_str("import type { Channel, Project, Sample } from \"oxitone\";\n");
    } else {
        let _ = writeln!(
            out,
            "import {{ {}, type Channel, type Project, type Sample }} from \"oxitone\";",
            value_imports.join(", ")
        );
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
    out.push_str(
        "export function createChannels(\n  project: Project,\n  mix: ProjectMix,\n): { samples: ProjectSamples; channels: ProjectChannels } {\n",
    );
    if mapped.snapshot.channels.is_empty() {
        out.push_str("  void mix;\n");
    }
    if mapped.snapshot.samples.is_empty() && mapped.snapshot.channels.is_empty() {
        out.push_str("  void project;\n");
    }

    for sample in &mapped.snapshot.samples {
        let var = &sample_vars[&sample.id];
        let fmt = sample_format_str(sample.format);
        let _ = writeln!(
            out,
            "  const {var} = project.addSample({{\n    assetUri: {},\n    sha256: {},\n    format: {},\n    sampleRate: {},\n    channels: {},\n    frames: {},\n  }});",
            ts_string(&sample.asset_uri),
            ts_string(&sample.sha256),
            ts_string(fmt),
            sample.sample_rate,
            sample.channels,
            sample.frames,
        );
    }

    for ch in &mapped.snapshot.channels {
        let var = &channel_vars[&ch.id];
        if let Some(comment) = mapped.channel_comments.get(&ch.id) {
            let _ = writeln!(out, "  // {comment}");
        }
        let instrument_expr = if ch.instrument.plugin_id == "oxitone.sampler" {
            let sample_id = ch
                .instrument
                .resources
                .as_ref()
                .and_then(|r| r.get("sample"))
                .expect("sampler requires sample resource");
            let s_var = &sample_vars[sample_id];
            if let Some(&root) = ch.instrument.parameters.get("rootKey") {
                format!("sampler({s_var}, {{ rootKey: {} }})", root.round() as u8)
            } else {
                format!("sampler({s_var})")
            }
        } else {
            "wavetable({ oscA: { wave: \"triangle\" }, amp: { release: 0.12 } })".to_string()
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
