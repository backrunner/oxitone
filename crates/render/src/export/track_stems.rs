//! Per-track stem export helper shared by [`crate::render_audio`].

use std::path::PathBuf;

use oxitone_core::wire::ProjectSnapshot;
use oxitone_core::OxitoneError;
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::export::targets::{
    build_stem_format_targets, io_err, isolate_track_snapshot, sanitize, ResolvedTarget,
};
use crate::render_audio::render_audio;
use crate::render_wav::{RenderOptions, RenderReport, StemMode};
use crate::transport::RangePoint;

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_track_stems(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
    targets: &[ResolvedTarget],
    sample_rate: u32,
    seed: u64,
    tail_seconds: f64,
    start: u64,
    end: u64,
) -> Result<RenderReport, OxitoneError> {
    std::fs::create_dir_all(&options.path).map_err(|e| io_err(&options.path, e.to_string()))?;
    let mut pass = options.clone();
    pass.stems = StemMode::None;
    pass.start = Some(RangePoint::Frames(start));
    pass.end = Some(RangePoint::Frames(end));
    pass.formats = build_stem_format_targets(&options.path, "master", targets);
    if targets.len() == 1 {
        pass.path = PathBuf::from(pass.formats[0].path.clone().unwrap());
        pass.format = Some(targets[0].format);
        pass.formats.clear();
    }
    let mut report = render_audio(snapshot, registry, samples, &pass)?;
    let mut tracks: Vec<_> = snapshot
        .tracks
        .iter()
        .filter(|t| t.enabled != Some(false))
        .collect();
    oxitone_core::sort::stable_sort_by(&mut tracks, |a, b| a.id.cmp(&b.id));
    let tempo_table =
        oxitone_graph::compile::effective_tempo_table(snapshot, sample_rate, seed, tail_seconds)?;
    for track in tracks {
        let isolated = isolate_track_snapshot(snapshot, &tempo_table, &track.id);
        let safe = sanitize(&track.id);
        pass.formats = build_stem_format_targets(&options.path, &safe, targets);
        if targets.len() == 1 {
            pass.path = PathBuf::from(pass.formats[0].path.clone().unwrap());
            pass.format = Some(targets[0].format);
            pass.formats.clear();
        }
        let mut stem = render_audio(&isolated, registry, samples, &pass)?;
        for file in &mut stem.files {
            file.stem = Some(track.id.clone());
        }
        report.files.extend(stem.files);
    }
    Ok(report)
}
