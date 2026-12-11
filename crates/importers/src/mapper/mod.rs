//! Maps format-agnostic [`ImportedProject`] IR into an Oxitone [`ProjectSnapshot`] + emitter metadata.

pub mod automation;
pub mod mixer_graph;
pub mod patterns;
pub mod playlist;
pub mod samples;

use std::collections::BTreeMap;
use std::path::Path;

use oxitone_core::wire::{
    ChannelSpec, InstrumentRef, MarkerSpec, ProjectSnapshot, TempoCurve, TempoSegment,
    TimeSignatureSegment,
};
use oxitone_core::{Beat, OxitoneError, PROTOCOL_VERSION};

use crate::diagnostics::{DiagnosticCollector, ImportSummary};
use crate::ir::{ImportedChannelKind, ImportedEffectSlot, ImportedProject};
use crate::options::ImportOptions;

/// Validated Oxitone snapshot paired with rich source annotations for readable TS code generation.
#[derive(Debug)]
pub struct MappedProject {
    pub snapshot: ProjectSnapshot,
    pub sample_labels: BTreeMap<String, String>,
    pub channel_comments: BTreeMap<String, String>,
    pub mixer_fx_notes: BTreeMap<String, Vec<ImportedEffectSlot>>,
    pub automation_names: BTreeMap<String, String>,
    pub summary: ImportSummary,
}

/// Map an [`ImportedProject`] into an Oxitone [`MappedProject`] and publish referenced samples.
pub fn map_project(
    ir: &ImportedProject,
    options: &ImportOptions,
    diagnostics: &mut DiagnosticCollector,
) -> Result<MappedProject, OxitoneError> {
    let project_id = "prj_imported".to_string();
    let sample_table = samples::resolve_and_publish_samples(
        ir,
        &options.output_dir,
        &options.sample_search_dirs,
        diagnostics,
    )?;
    let mixer = mixer_graph::map_mixer(ir, options.keep_empty_mixer, diagnostics);

    let mut channels = Vec::new();
    let mut channel_ids: BTreeMap<usize, String> = BTreeMap::new();
    let mut channel_comments: BTreeMap<String, String> = BTreeMap::new();
    let mut next_ch = 1usize;

    for ch in &ir.channels {
        match ch.kind {
            ImportedChannelKind::Automation => continue,
            ImportedChannelKind::AudioClip => {
                // Audio Clips play via SampleClip on the Playlist; no synth Channel needed.
                continue;
            }
            ImportedChannelKind::Layer => {
                diagnostics.warn(
                    "IMPORT_CHANNEL_LAYER_SKIPPED",
                    format!(
                        "channel {:?} is a Layer controller and was skipped",
                        ch.name
                    ),
                    Some(format!("channels[{}]", ch.source_index)),
                );
                continue;
            }
            ImportedChannelKind::Sampler | ImportedChannelKind::Synth => {}
        }

        let ch_id = format!("chn_{next_ch:04}");
        next_ch += 1;
        channel_ids.insert(ch.source_index, ch_id.clone());

        let mixer_channel_id = mixer
            .bus_ids
            .get(&ch.mixer_bus_index)
            .cloned()
            .unwrap_or_else(|| mixer_graph::MASTER_ID.to_string());

        let instrument = if ch.kind == ImportedChannelKind::Sampler {
            if let Some(sample_id) = sample_table.channel_sample_ids.get(&ch.source_index) {
                let mut params = BTreeMap::new();
                if ch.root_key != 60 {
                    params.insert("rootKey".to_string(), f64::from(ch.root_key));
                }
                let mut resources = BTreeMap::new();
                resources.insert("sample".to_string(), sample_id.clone());
                InstrumentRef {
                    instance_id: None,
                    plugin_id: "oxitone.sampler".to_string(),
                    plugin_version: "1.0.0".to_string(),
                    parameters: params,
                    resources: Some(resources),
                    state: None,
                }
            } else {
                channel_comments.insert(
                    ch_id.clone(),
                    format!(
                        "Placeholder synth: missing sampler audio {:?}",
                        ch.sample_path.as_deref().unwrap_or("<none>")
                    ),
                );
                placeholder_wavetable()
            }
        } else {
            let plugin_label = ch.plugin_name.as_deref().unwrap_or("Generator");
            diagnostics.warn(
                "IMPORT_INSTRUMENT_PLACEHOLDER",
                format!(
                    "channel {:?} instrument {:?} mapped to placeholder wavetable synth",
                    ch.name, plugin_label
                ),
                Some(format!("channels[{}]", ch.source_index)),
            );
            channel_comments.insert(
                ch_id.clone(),
                format!("Placeholder wavetable for source instrument {plugin_label:?}"),
            );
            placeholder_wavetable()
        };

        channels.push(ChannelSpec {
            midi_routes: None,
            id: ch_id,
            name: Some(ch.name.clone()),
            instrument,
            effect_chain: Vec::new(),
            level: ch.level.clamp(0.0, 2.0),
            pan: ch.pan.clamp(-1.0, 1.0),
            swing: None,
            mixer_channel_id,
            output_routes: None,
            mute: if ch.mute { Some(true) } else { None },
            solo: None,
        });
    }

    let mut mapped_patterns = patterns::map_patterns(ir, &channel_ids, diagnostics)?;
    let mapped_playlist =
        playlist::map_playlist(ir, &mut mapped_patterns, &sample_table, diagnostics);
    let mapped_auto = automation::map_automation(
        ir,
        &project_id,
        &channel_ids,
        &mixer.bus_ids,
        &mapped_playlist.track_ids,
        diagnostics,
    )?;

    let markers: Vec<MarkerSpec> = ir
        .markers
        .iter()
        .enumerate()
        .map(|(i, m)| MarkerSpec {
            id: format!("mrk_{:04}", i + 1),
            name: Some(m.name.clone()),
            start_beat: m.start_beat,
        })
        .collect();

    let automation_clips = if mapped_auto.clips.is_empty() {
        None
    } else {
        Some(mapped_auto.clips)
    };

    let summary = ImportSummary {
        channels: channels.len(),
        samples: sample_table.samples.len(),
        mixer_buses: mixer.buses.len(),
        patterns: mapped_patterns.patterns.len(),
        tracks: mapped_playlist.tracks.len(),
        pattern_clips: mapped_playlist.pattern_clips.len(),
        sample_clips: mapped_playlist.sample_clips.len(),
        automation_lanes: mapped_auto.lanes.len(),
        automation_clips: automation_clips.as_ref().map_or(0, Vec::len),
        markers: markers.len(),
        warnings: 0,
        infos: 0,
    };

    let snapshot = ProjectSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        revision: 1,
        id: project_id,
        name: ir.name.clone(),
        sample_rate: ir.sample_rate,
        block_size: 128,
        seed: ir.seed,
        tempo_map: vec![TempoSegment {
            start_beat: Beat::ZERO,
            bpm: ir.bpm,
            curve: Some(TempoCurve::Step),
        }],
        time_signature_map: vec![TimeSignatureSegment {
            start_bar: 1,
            numerator: ir.time_signature.0,
            denominator: ir.time_signature.1,
        }],
        markers,
        tracks: mapped_playlist.tracks,
        patterns: mapped_patterns.patterns,
        pattern_clips: mapped_playlist.pattern_clips,
        sample_clips: mapped_playlist.sample_clips,
        samples: sample_table.samples,
        channels,
        mixer_channels: mixer.buses,
        automation: mapped_auto.lanes,
        automation_clips,
    };

    cleanup_staging_dir(&options.output_dir);

    Ok(MappedProject {
        snapshot,
        sample_labels: sample_table.sample_labels,
        channel_comments,
        mixer_fx_notes: mixer.fx_notes,
        automation_names: mapped_auto.lane_names,
        summary,
    })
}

fn placeholder_wavetable() -> InstrumentRef {
    let mut parameters = BTreeMap::new();
    // Clean default triangle-like pluck/keys tone so placeholder channels sound pleasant.
    parameters.insert("oscA.wavetable".to_string(), 3.0);
    parameters.insert("amp.release".to_string(), 0.12);
    InstrumentRef {
        instance_id: None,
        plugin_id: "oxitone.wavetable".to_string(),
        plugin_version: "1.0.0".to_string(),
        parameters,
        resources: None,
        state: None,
    }
}

fn cleanup_staging_dir(output_dir: &Path) {
    let stage = output_dir.join(".oxitone-import-stage");
    let _ = std::fs::remove_dir_all(stage);
}
