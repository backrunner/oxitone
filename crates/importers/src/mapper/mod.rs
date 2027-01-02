//! Maps format-agnostic [`ImportedProject`] IR into an Oxitone [`ProjectSnapshot`] + emitter metadata.

pub mod automation;
mod automation_curve;
mod channels;
mod lane_scale;
mod mixer_cycles;
pub mod mixer_graph;
pub mod patterns;
pub mod playlist;
pub mod plugins;
mod sample_timing;
pub mod samples;
mod stretched_samples;
mod tempo_automation;

use std::collections::BTreeMap;
use std::path::Path;

use oxitone_core::wire::{
    MarkerSpec, ProjectSnapshot, TempoCurve, TempoSegment, TimeSignatureSegment,
};
use oxitone_core::{Beat, OxitoneError, PROTOCOL_VERSION};

use self::mixer_graph::TsMixerInsert;
use self::plugins::vst3_resolve::MappedVst3Binding;
use crate::diagnostics::{DiagnosticCollector, ImportSummary};
use crate::ir::{ImportedEffectSlot, ImportedProject};
use crate::options::ImportOptions;

/// Validated Oxitone snapshot paired with rich source annotations for readable TS code generation.
#[derive(Debug)]
pub struct MappedProject {
    pub snapshot: ProjectSnapshot,
    pub sample_labels: BTreeMap<String, String>,
    pub channel_comments: BTreeMap<String, String>,
    pub channel_vst3_bindings: BTreeMap<String, MappedVst3Binding>,
    pub mixer_fx_notes: BTreeMap<String, Vec<ImportedEffectSlot>>,
    pub mixer_ts_inserts: BTreeMap<String, Vec<TsMixerInsert>>,
    pub automation_names: BTreeMap<String, String>,
    pub summary: ImportSummary,
}

impl MappedProject {
    pub fn has_vst3_passthrough(&self) -> bool {
        !self.channel_vst3_bindings.is_empty()
            || self
                .mixer_ts_inserts
                .values()
                .flatten()
                .any(|ins| matches!(ins, TsMixerInsert::Vst3 { .. }))
    }
}

/// Map an [`ImportedProject`] into an Oxitone [`MappedProject`] and publish referenced samples.
pub fn map_project(
    ir: &ImportedProject,
    options: &ImportOptions,
    diagnostics: &mut DiagnosticCollector,
) -> Result<MappedProject, OxitoneError> {
    let project_id = "prj_imported".to_string();
    let mut sample_table = samples::resolve_and_publish_samples(
        ir,
        &options.output_dir,
        &options.sample_search_dirs,
        diagnostics,
    )?;
    let mixer = mixer_graph::map_mixer(ir, options, diagnostics);

    let mapped_channels = channels::map_channels(ir, &sample_table, &mixer, options, diagnostics);

    let mut mapped_patterns = patterns::map_patterns(ir, &mapped_channels.playable, diagnostics)?;
    let mapped_playlist = playlist::map_playlist(
        ir,
        &mut mapped_patterns,
        &sample_table,
        &mapped_channels.all_ids,
        diagnostics,
    );

    let mapped_auto = automation::map_automation(
        ir,
        &project_id,
        &mapped_channels.all_ids,
        &mixer.bus_ids,
        &mixer.buses,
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

    let mut summary = ImportSummary {
        channels: mapped_channels.channels.len(),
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

    let mut snapshot = ProjectSnapshot {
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
        channels: mapped_channels.channels,
        mixer_channels: mixer.buses,
        automation: mapped_auto.lanes,
        automation_clips,
    };

    sample_timing::apply_sample_timings(
        &mut snapshot,
        &mapped_playlist.sample_timings,
        &mut sample_table.sample_labels,
        &options.output_dir,
        diagnostics,
    )?;
    summary.samples = snapshot.samples.len();

    cleanup_staging_dir(&options.output_dir);

    Ok(MappedProject {
        snapshot,
        sample_labels: sample_table.sample_labels,
        channel_comments: mapped_channels.comments,
        channel_vst3_bindings: mapped_channels.vst3_bindings,
        mixer_fx_notes: mixer.fx_notes,
        mixer_ts_inserts: mixer.ts_inserts,
        automation_names: mapped_auto.lane_names,
        summary,
    })
}

fn cleanup_staging_dir(output_dir: &Path) {
    let stage = output_dir.join(".oxitone-import-stage");
    let _ = std::fs::remove_dir_all(stage);
}
