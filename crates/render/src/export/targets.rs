//! Target path resolution and track-stem project isolation for multi-format export.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{AudioExportFormat, ProjectSnapshot, RenderFormatTarget};

use crate::export::format_extension;
use crate::render_wav::{BitDepth, DitherMode, RenderOptions};

#[derive(Clone)]
pub(crate) struct ResolvedTarget {
    pub format: AudioExportFormat,
    pub explicit_path: Option<PathBuf>,
    pub bit_depth: BitDepth,
    pub dither: DitherMode,
    pub bitrate_kbps: Option<u32>,
    pub quality: Option<f64>,
    pub compression_level: Option<u8>,
}

pub(crate) fn sanitize(stem: &str) -> String {
    stem.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub(crate) fn io_err(path: &Path, message: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(
        codes::INVALID_PROJECT,
        message.into(),
        path.display().to_string(),
    )
}

fn wav_depth_from_wire(d: Option<oxitone_core::wire::BitDepth>, fallback: BitDepth) -> BitDepth {
    match d {
        Some(oxitone_core::wire::BitDepth::Pcm16) => BitDepth::Pcm16,
        Some(oxitone_core::wire::BitDepth::Pcm24) => BitDepth::Pcm24,
        Some(oxitone_core::wire::BitDepth::Float32) => BitDepth::Float32,
        None => fallback,
    }
}

fn dither_from_wire(d: Option<oxitone_core::wire::Dither>, fallback: DitherMode) -> DitherMode {
    match d {
        Some(oxitone_core::wire::Dither::None) => DitherMode::None,
        Some(oxitone_core::wire::Dither::Tpdf) => DitherMode::Tpdf,
        None => fallback,
    }
}

pub(crate) fn resolve_targets(options: &RenderOptions) -> Vec<ResolvedTarget> {
    if !options.formats.is_empty() {
        return options
            .formats
            .iter()
            .map(|t| ResolvedTarget {
                format: t.format,
                explicit_path: t.path.as_ref().map(PathBuf::from),
                bit_depth: wav_depth_from_wire(t.bit_depth, options.bit_depth),
                dither: dither_from_wire(t.dither, options.dither),
                bitrate_kbps: t.bitrate_kbps.or(options.bitrate_kbps),
                quality: t.quality.or(options.quality),
                compression_level: t.compression_level.or(options.compression_level),
            })
            .collect();
    }
    vec![ResolvedTarget {
        format: options.format.unwrap_or(AudioExportFormat::Wav),
        explicit_path: None,
        bit_depth: options.bit_depth,
        dither: options.dither,
        bitrate_kbps: options.bitrate_kbps,
        quality: options.quality,
        compression_level: options.compression_level,
    }]
}

/// One reservation set spans the master, all formats and every stem. Compare
/// names case-insensitively so a project is also safe on a default macOS volume.
#[derive(Default)]
pub(crate) struct OutputPaths(BTreeSet<String>);

impl OutputPaths {
    pub fn reserve(&mut self, candidate: PathBuf, format: AudioExportFormat) -> PathBuf {
        let stem = candidate
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let ext = format_extension(format);
        let mut path = candidate.clone();
        let mut suffix = 0;
        loop {
            let normalized = std::path::absolute(&path).unwrap_or_else(|_| path.clone());
            if self.0.insert(normalized.to_string_lossy().to_lowercase()) {
                return path;
            }
            suffix += 1;
            path = candidate.with_file_name(format!("{stem}_{suffix}.{ext}"));
        }
    }

    pub fn stem(&mut self, dir: &Path, name: &str, format: AudioExportFormat) -> PathBuf {
        let ext = format_extension(format);
        self.reserve(dir.join(format!("{name}.{ext}")), format)
    }
}

pub(crate) fn resolve_single_path(
    base: &Path,
    target: &ResolvedTarget,
    multi: bool,
    used: &mut OutputPaths,
) -> PathBuf {
    let ext = format_extension(target.format);
    let candidate = if let Some(p) = &target.explicit_path {
        p.clone()
    } else if !multi {
        base.to_path_buf()
    } else {
        base.with_extension(ext)
    };
    used.reserve(candidate, target.format)
}

pub(crate) fn build_stem_format_targets(
    dir: &Path,
    stem_name: &str,
    targets: &[ResolvedTarget],
    used: &mut OutputPaths,
) -> Vec<RenderFormatTarget> {
    targets
        .iter()
        .map(|t| {
            let candidate = used.stem(dir, stem_name, t.format);
            RenderFormatTarget {
                format: t.format,
                path: Some(candidate.display().to_string()),
                bit_depth: t.bit_depth.into_wire(),
                dither: t.dither.into_wire(),
                bitrate_kbps: t.bitrate_kbps,
                quality: t.quality,
                compression_level: t.compression_level,
            }
        })
        .collect()
}

pub(crate) fn isolate_track_snapshot(
    snapshot: &ProjectSnapshot,
    tempo_table: &[oxitone_core::wire::TempoSegment],
    track_id: &str,
) -> ProjectSnapshot {
    let mut isolated = snapshot.clone();
    freeze_tempo(&mut isolated, tempo_table.to_vec());
    for other in &mut isolated.tracks {
        other.enabled = Some(other.id == track_id);
    }
    isolated
}

/// Preserve the original performance clock when changing which clips feed the graph.
pub(crate) fn freeze_tempo(
    isolated: &mut ProjectSnapshot,
    tempo_table: Vec<oxitone_core::wire::TempoSegment>,
) {
    let removed_tempo_ids: Vec<String> = isolated
        .automation
        .iter()
        .filter(|l| l.target.entity_id == isolated.id && l.target.parameter_id == "tempo")
        .map(|l| l.id.clone())
        .collect();
    isolated.tempo_map = tempo_table;
    isolated
        .automation
        .retain(|lane| lane.target.entity_id != isolated.id || lane.target.parameter_id != "tempo");
    if let Some(clips) = &mut isolated.automation_clips {
        clips.retain(|c| !removed_tempo_ids.contains(&c.lane_id));
    }
}
