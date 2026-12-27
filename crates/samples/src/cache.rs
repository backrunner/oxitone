//! Prepared-sample cache keyed by source, edits, musical length and SRC settings.
//! Control thread only: a plain `Mutex<HashMap>` behind `Arc`, never
//! touched from the audio callback.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use oxitone_core::canonical::to_canonical_json;
use oxitone_core::error::codes;
use oxitone_core::wire::{ResampleQuality, SampleFormat, SampleRef};
use oxitone_core::{Beat, OxitoneError};

use crate::edit::prepare_with_quality;
use crate::types::{DecodedSample, PreparedSample};

/// Cache key: identical assets with identical edits at the same engine rate
/// and resampling tier share one prepared segment.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    /// Lowercase hex SHA-256 of the original asset bytes.
    pub content_sha256: String,
    // A hit skips decoding. A different declaration must still pass source validation.
    pub source_format: SampleFormat,
    pub source_sample_rate: u32,
    pub source_channels: u8,
    pub source_frames: u64,
    pub musical_length_beats: Option<Beat>,
    /// Lowercase hex SHA-256 of the canonical JSON of the edit spec.
    pub edit_sha256: String,
    pub target_sample_rate: u32,
    pub resample_quality: ResampleQuality,
}

impl CacheKey {
    pub fn new(sample_ref: &SampleRef, target_sample_rate: u32) -> Result<Self, OxitoneError> {
        Self::with_quality(sample_ref, target_sample_rate, ResampleQuality::Sinc256)
    }

    pub fn with_quality(
        sample_ref: &SampleRef,
        target_sample_rate: u32,
        resample_quality: ResampleQuality,
    ) -> Result<Self, OxitoneError> {
        Ok(Self {
            content_sha256: sample_ref.sha256.to_ascii_lowercase(),
            source_format: sample_ref.format,
            source_sample_rate: sample_ref.sample_rate,
            source_channels: sample_ref.channels,
            source_frames: sample_ref.frames,
            musical_length_beats: sample_ref.musical_length_beats,
            edit_sha256: edit_spec_hash(sample_ref)?,
            target_sample_rate,
            resample_quality,
        })
    }
}

fn edit_spec_hash(sample_ref: &SampleRef) -> Result<String, OxitoneError> {
    let canonical = to_canonical_json(&sample_ref.edits)?;
    Ok(crate::sha256_hex(canonical.as_bytes()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
    content_sha256: String,
}

/// Memoized [`PreparedSample`] store for the compile/prepare phase.
#[derive(Default)]
pub struct SampleCache {
    inner: Mutex<HashMap<CacheKey, Arc<PreparedSample>>>,
    verified_files: Mutex<HashMap<PathBuf, FileStamp>>,
}

impl SampleCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check whether `path` still exists as an ordinary file matching the last
    /// verified `(len, modified, sha256)` stamp. Missing files fail closed with
    /// `AssetUnavailable`; modified files return `Ok(false)` to trigger re-decode.
    pub fn is_file_verified(
        &self,
        path: &Path,
        expected_sha256: &str,
    ) -> Result<bool, OxitoneError> {
        let meta = std::fs::metadata(path).map_err(|error| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("failed to stat sample: {error}"),
                path.display().to_string(),
            )
        })?;
        if !meta.is_file() {
            return Err(OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                "sample path is not an ordinary file",
                path.display().to_string(),
            ));
        }
        let guard = self.verified_files.lock().expect("sample cache poisoned");
        Ok(guard.get(path).is_some_and(|stamp| {
            stamp.len == meta.len()
                && stamp.modified == meta.modified().ok()
                && stamp.content_sha256 == expected_sha256.to_ascii_lowercase()
        }))
    }

    /// Record a freshly verified file's metadata stamp so later graph swaps can
    /// reuse its cached `PreparedSample` without re-reading/decoding disk bytes.
    pub fn record_file_verified(&self, path: PathBuf, expected_sha256: &str) {
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.is_file() {
                self.verified_files
                    .lock()
                    .expect("sample cache poisoned")
                    .insert(
                        path,
                        FileStamp {
                            len: meta.len(),
                            modified: meta.modified().ok(),
                            content_sha256: expected_sha256.to_ascii_lowercase(),
                        },
                    );
            }
        }
    }

    pub fn get(&self, key: &CacheKey) -> Option<Arc<PreparedSample>> {
        self.inner
            .lock()
            .expect("sample cache poisoned")
            .get(key)
            .cloned()
    }

    pub fn insert(&self, key: CacheKey, sample: PreparedSample) -> Arc<PreparedSample> {
        let shared = Arc::new(sample);
        self.inner
            .lock()
            .expect("sample cache poisoned")
            .insert(key, shared.clone());
        shared
    }

    pub fn len(&self) -> usize {
        self.inner.lock().expect("sample cache poisoned").len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&self) {
        self.inner.lock().expect("sample cache poisoned").clear();
        self.verified_files
            .lock()
            .expect("sample cache poisoned")
            .clear();
    }
}

/// Cache-aware [`prepare`]: returns the shared prepared segment when the
/// source, musical length, edits and target format were prepared before.
pub fn prepare_cached(
    cache: &SampleCache,
    sample_ref: &SampleRef,
    decoded: &DecodedSample,
    target_sample_rate: u32,
) -> Result<Arc<PreparedSample>, OxitoneError> {
    prepare_cached_with_quality(
        cache,
        sample_ref,
        decoded,
        target_sample_rate,
        ResampleQuality::Sinc256,
    )
}

/// Cache-aware [`prepare_with_quality`].
pub fn prepare_cached_with_quality(
    cache: &SampleCache,
    sample_ref: &SampleRef,
    decoded: &DecodedSample,
    target_sample_rate: u32,
    resample_quality: ResampleQuality,
) -> Result<Arc<PreparedSample>, OxitoneError> {
    let key = CacheKey::with_quality(sample_ref, target_sample_rate, resample_quality)?;
    if let Some(hit) = cache.get(&key) {
        return Ok(hit);
    }
    let prepared = prepare_with_quality(sample_ref, decoded, target_sample_rate, resample_quality)?;
    Ok(cache.insert(key, prepared))
}

#[cfg(test)]
#[path = "../tests/unit/cache.rs"]
mod tests;
