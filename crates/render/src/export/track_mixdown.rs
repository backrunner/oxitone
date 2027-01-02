//! Mix a single track down to one file, so its instruments and inserts can rest afterwards.

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::pcg32::{hash64, Hash64Part};
use oxitone_core::wire::{ProjectSnapshot, TrackMixdown, TrackTap};
use oxitone_graph::compile::{content_end, effective_tempo_table};
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::export::isolate::isolate_track;
use crate::export::targets::{resolve_single_path, resolve_targets, OutputPaths};
use crate::export::write::{write_files, FileSpec, Window};
use crate::render_audio::{compile_graph, tail_frames};
use crate::render_wav::{RenderOptions, RenderReport, StemMode};
use crate::transport::resolve_range;

fn invalid(message: impl Into<String>, path: &str) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message.into(), path)
}

/// The range defaults to the whole project, so the file lines up with the mix when placed at bar 1.
pub(crate) fn render_track_mixdown(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
    mixdown: &TrackMixdown,
) -> Result<RenderReport, OxitoneError> {
    let tap = mixdown.tap.unwrap_or_default();
    if options.stems != StemMode::None {
        return Err(invalid(
            "a single-track mixdown writes one file; remove stems",
            "$.stems",
        ));
    }
    if options.include_metronome && tap == TrackTap::MixerInput {
        return Err(invalid(
            "the metronome joins at the master; use the master tap or leave it out",
            "$.includeMetronome",
        ));
    }
    // The track is named explicitly, so its own off, mute and solo switches do not apply.
    let mut source = snapshot.clone();
    let track = source
        .tracks
        .iter_mut()
        .find(|track| track.id == mixdown.id)
        .ok_or_else(|| invalid(format!("unknown track {:?}", mixdown.id), "$.track.id"))?;
    track.enabled = None;
    track.mute = None;

    let sample_rate = options.sample_rate.unwrap_or(snapshot.sample_rate);
    let seed = options.seed.unwrap_or(snapshot.seed);
    let tail_seconds = options.tail_seconds.unwrap_or(0.0);
    let tempo = effective_tempo_table(snapshot, sample_rate, seed, tail_seconds)?;
    let isolated = isolate_track(&source, &tempo, &mixdown.id, options.respect_solo);

    let mut graph = compile_graph(&isolated, registry, samples, options)?;
    graph.plan.content_end_beat = content_end(&source, &graph.plan.tempo)?;
    let (start, end) = resolve_range(
        options.start.as_ref(),
        options.end.as_ref(),
        graph.plan(),
        &snapshot.markers,
    )?;
    graph.play_only_track(&mixdown.id);
    let skip = match tap {
        TrackTap::MixerInput => graph.tap_track(&mixdown.id),
        TrackTap::Master => 0,
    };
    let latency = match tap {
        TrackTap::MixerInput => 0,
        TrackTap::Master => graph.graph_latency_frames(),
    };
    let window = Window {
        start,
        frames: tail_frames(end, tail_seconds, sample_rate)? - start,
        skip,
    };

    let targets = resolve_targets(options);
    let mut used = OutputPaths::default();
    let specs = targets
        .iter()
        .map(|target| FileSpec {
            stem: Some(mixdown.id.clone()),
            buses: Vec::new(),
            path: resolve_single_path(&options.path, target, targets.len() > 1, &mut used),
            target,
        })
        .collect();
    let dither = hash64(&[
        Hash64Part::Int(seed),
        Hash64Part::Str(mixdown.id.as_str().into()),
    ]);
    let files = write_files(&mut graph, specs, &window, options, seed, dither)?;
    Ok(RenderReport {
        files,
        graph_latency_frames: latency,
    })
}
