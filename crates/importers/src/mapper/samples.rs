//! Sample path resolution and content-addressed asset publishing into `<out>/assets/`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use oxitone_core::wire::{CacheSampleRequest, SampleRef};
use oxitone_core::{OxitoneError, PROTOCOL_VERSION};
use oxitone_samples::cache_sample;

use crate::diagnostics::DiagnosticCollector;
use crate::ir::ImportedProject;

const MAX_SEARCH_DEPTH: usize = 4;

/// Imported sample registry mapping source channel indices -> Oxitone `SampleRef` IDs.
#[derive(Debug, Default)]
pub struct ImportedSampleTable {
    pub samples: Vec<SampleRef>,
    /// Source channel index -> Oxitone `sample_id`.
    pub channel_sample_ids: BTreeMap<usize, String>,
    /// Original human label per sample ID (for readable TS variable names).
    pub sample_labels: BTreeMap<String, String>,
}

/// Resolve and publish all sample assets referenced by Sampler / AudioClip channels.
pub fn resolve_and_publish_samples(
    project: &ImportedProject,
    output_dir: &Path,
    search_dirs: &[PathBuf],
    diagnostics: &mut DiagnosticCollector,
) -> Result<ImportedSampleTable, OxitoneError> {
    let assets_dir = output_dir.join("assets");
    let mut table = ImportedSampleTable::default();
    let mut by_sha256: HashMap<String, String> = HashMap::new();
    let mut next_sample_idx = 1usize;

    for ch in &project.channels {
        let Some(raw_path) = ch.sample_path.as_deref() else {
            continue;
        };
        let resolved = resolve_sample_source(
            raw_path,
            &project.embedded_assets,
            project.source_base_dir.as_deref(),
            search_dirs,
            output_dir,
        );
        let Some((temp_cleanup, source_file)) = resolved else {
            diagnostics.warn(
                "IMPORT_SAMPLE_MISSING",
                format!(
                    "could not locate audio sample {:?} referenced by channel {:?}",
                    raw_path, ch.name
                ),
                Some(format!("channels[{}]", ch.source_index)),
            );
            continue;
        };

        let cache_res = cache_sample(&CacheSampleRequest {
            protocol_version: PROTOCOL_VERSION.to_string(),
            path: source_file.display().to_string(),
            cache_dir: assets_dir.display().to_string(),
        });
        if let Some(tmp) = temp_cleanup {
            let _ = fs::remove_file(tmp);
        }

        let cached = match cache_res {
            Ok(info) => info,
            Err(err) => {
                diagnostics.warn(
                    "IMPORT_SAMPLE_DECODE_FAILED",
                    format!(
                        "failed to decode sample {:?} for channel {:?}: {}",
                        raw_path, ch.name, err.message
                    ),
                    Some(format!("channels[{}]", ch.source_index)),
                );
                continue;
            }
        };

        if let Some(existing_id) = by_sha256.get(&cached.sha256) {
            table
                .channel_sample_ids
                .insert(ch.source_index, existing_id.clone());
            continue;
        }

        let sample_id = format!("smp_{next_sample_idx:04}");
        next_sample_idx += 1;
        let uri = format!("assets/{}.wav", cached.sha256);
        let label = basename_of(raw_path)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| ch.name.clone());

        by_sha256.insert(cached.sha256.clone(), sample_id.clone());
        table.sample_labels.insert(sample_id.clone(), label);
        table
            .channel_sample_ids
            .insert(ch.source_index, sample_id.clone());
        table.samples.push(SampleRef {
            id: sample_id,
            asset_uri: uri,
            sha256: cached.sha256,
            format: cached.format,
            sample_rate: cached.sample_rate,
            channels: cached.channels,
            frames: cached.frames,
            edits: None,
            musical_length_beats: None,
            provenance: Some(cached.provenance),
        });
    }

    Ok(table)
}

fn resolve_sample_source(
    raw_path: &str,
    embedded: &BTreeMap<String, Vec<u8>>,
    source_base_dir: Option<&Path>,
    search_dirs: &[PathBuf],
    output_dir: &Path,
) -> Option<(Option<PathBuf>, PathBuf)> {
    let normalized = raw_path.replace('\\', "/");
    let base = basename_of(&normalized)?;

    // 1. Embedded archive entry (exact normalized match or case-insensitive basename match).
    let embedded_bytes = embedded.get(&normalized).or_else(|| {
        embedded
            .iter()
            .find(|(k, _)| basename_of(k).is_some_and(|kb| kb.eq_ignore_ascii_case(base)))
            .map(|(_, v)| v)
    });
    if let Some(bytes) = embedded_bytes {
        if let Some(staged) = stage_temp_bytes(output_dir, base, bytes) {
            return Some((Some(staged.clone()), staged));
        }
    }

    // 2. Direct path if it exists locally (same platform).
    let direct = Path::new(raw_path);
    if direct.is_file() {
        return Some((None, direct.to_path_buf()));
    }

    // 3. Explicit search directories, then source project parent directory.
    let mut roots: Vec<&Path> = search_dirs.iter().map(PathBuf::as_path).collect();
    if let Some(parent) = source_base_dir {
        roots.push(parent);
    }
    for root in roots {
        let joined = root.join(&normalized);
        if joined.is_file() {
            return Some((None, joined));
        }
        if let Some(found) = find_by_basename(root, base, MAX_SEARCH_DEPTH) {
            return Some((None, found));
        }
    }
    None
}

fn stage_temp_bytes(output_dir: &Path, basename: &str, bytes: &[u8]) -> Option<PathBuf> {
    let stage_dir = output_dir.join(".oxitone-import-stage");
    fs::create_dir_all(&stage_dir).ok()?;
    let safe_name: String = basename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = stage_dir.join(format!("{}-{safe_name}", std::process::id()));
    fs::write(&path, bytes).ok()?;
    Some(path)
}

fn find_by_basename(dir: &Path, target: &str, depth: usize) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(target))
            {
                return Some(path);
            }
        } else if depth > 0 && path.is_dir() && !path.is_symlink() {
            subdirs.push(path);
        }
    }
    subdirs.sort();
    for sub in subdirs {
        if let Some(found) = find_by_basename(&sub, target, depth - 1) {
            return Some(found);
        }
    }
    None
}

fn basename_of(raw: &str) -> Option<&str> {
    let trimmed = raw.trim().trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next()?;
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}
