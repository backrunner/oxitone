//! Sample asset store: resolves `SampleRef.assetUri` against an optional
//! base directory, decodes and edit-bakes through `oxitone-samples`, and
//! memoizes prepared segments in a `SampleCache`. Control thread only.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{ProjectSnapshot, ResampleQuality, SampleRef};
use oxitone_graph::compile::PlanSampleProvider;
use oxitone_samples::{
    load_asset, prepare_cached_with_quality, CacheKey, PreparedSample, SampleCache,
};

struct Binding {
    source: SampleRef,
    pcm: Arc<PreparedSample>,
}

/// Control-thread sample store shared by the plan compiler and instrument
/// creation.
pub struct SampleStore {
    base_dir: Option<PathBuf>,
    cache: Arc<SampleCache>,
    target_rate: Cell<u32>,
    resample_quality: Cell<ResampleQuality>,
    injected: Option<BTreeMap<String, Arc<PreparedSample>>>,
    prepared: RefCell<BTreeMap<String, Binding>>,
}

impl SampleStore {
    /// `base_dir` resolves relative asset URIs; absolute URIs are used
    /// as-is. Without a base dir, relative URIs resolve against the process
    /// working directory.
    pub fn new(base_dir: Option<PathBuf>) -> Self {
        Self::with_shared_cache(base_dir, Arc::new(SampleCache::new()))
    }

    /// Share a persistent [`SampleCache`] across graph rebuilds so unchanged
    /// audio assets skip disk reads, decoding and resampling during live swaps.
    pub fn with_shared_cache(base_dir: Option<PathBuf>, cache: Arc<SampleCache>) -> Self {
        Self {
            base_dir,
            cache,
            target_rate: Cell::new(48_000),
            resample_quality: Cell::new(ResampleQuality::Sinc256),
            injected: None,
            prepared: RefCell::new(BTreeMap::new()),
        }
    }

    /// In-memory store for tests/renders that inject prepared samples
    /// directly; asset URIs are never read.
    pub fn from_prepared(samples: Vec<(String, Arc<PreparedSample>)>, sample_rate: u32) -> Self {
        let mut store = Self::new(None);
        store.target_rate.set(sample_rate);
        store.injected = Some(samples.into_iter().collect());
        store
    }

    /// Engine sample rate prepared segments are converted to. Set by
    /// `RenderGraph::compile` before plan compilation.
    pub fn set_target_rate(&self, sample_rate: u32) {
        if self.target_rate.replace(sample_rate) != sample_rate {
            self.prepared.borrow_mut().clear();
        }
    }

    /// Sinc quality tier used when resampling decoded assets.
    pub fn set_resample_quality(&self, quality: ResampleQuality) {
        if self.resample_quality.replace(quality) != quality {
            self.prepared.borrow_mut().clear();
        }
    }

    /// Eagerly prepare every sample referenced by the snapshot so both
    /// provider traits hit the memo table. Failures are `AssetUnavailable`.
    pub fn prepare_all(
        &self,
        snapshot: &ProjectSnapshot,
        sample_rate: u32,
    ) -> Result<(), OxitoneError> {
        self.set_target_rate(sample_rate);
        // IDs belong to this revision. Only the content-addressed cache may
        // survive a rebuild, and file-backed hits must recheck the file stamp.
        self.prepared.borrow_mut().clear();
        for sample in &snapshot.samples {
            self.prepared_sample(sample)?;
        }
        Ok(())
    }

    /// Return a previously prepared sample by ID (control thread).
    pub fn get_prepared(&self, sample_id: &str) -> Option<Arc<PreparedSample>> {
        if let Some(injected) = &self.injected {
            return injected
                .get(sample_id)
                .filter(|pcm| pcm.sample_rate == self.target_rate.get())
                .cloned();
        }
        self.prepared
            .borrow()
            .get(sample_id)
            .map(|binding| binding.pcm.clone())
    }

    /// Configured sinc resampling tier.
    pub fn resample_quality(&self) -> ResampleQuality {
        self.resample_quality.get()
    }

    fn resolve(&self, asset_uri: &str) -> PathBuf {
        let path = Path::new(asset_uri);
        if path.is_absolute() {
            return path.to_path_buf();
        }
        match &self.base_dir {
            Some(base) => base.join(path),
            None => path.to_path_buf(),
        }
    }
}

impl PlanSampleProvider for SampleStore {
    fn prepared_sample(&self, sample: &SampleRef) -> Result<Arc<PreparedSample>, OxitoneError> {
        if self.target_rate.get() == 0 {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "sample store target rate is not set",
            ));
        }
        if self.injected.is_some() {
            return self.get_prepared(&sample.id).ok_or_else(|| {
                OxitoneError::with_path(
                    codes::ASSET_UNAVAILABLE,
                    format!(
                        "missing prepared PCM at {} Hz for {}",
                        self.target_rate.get(),
                        sample.id
                    ),
                    sample.asset_uri.clone(),
                )
            });
        }
        if let Some(binding) = self.prepared.borrow().get(&sample.id) {
            if binding.source == *sample {
                return Ok(binding.pcm.clone());
            }
        }
        let pcm = self.prepare_file(sample)?;
        self.prepared.borrow_mut().insert(
            sample.id.clone(),
            Binding {
                source: sample.clone(),
                pcm: pcm.clone(),
            },
        );
        Ok(pcm)
    }
}

impl SampleStore {
    fn prepare_file(&self, sample: &SampleRef) -> Result<Arc<PreparedSample>, OxitoneError> {
        let path = self.resolve(&sample.asset_uri);
        let key =
            CacheKey::with_quality(sample, self.target_rate.get(), self.resample_quality.get())?;
        if let Some(hit) = self.cache.get(&key) {
            if self.cache.is_file_verified(&path, &sample.sha256)? {
                return Ok(hit);
            }
        }
        let decoded = load_asset(&path, sample)?;
        let prepared = prepare_cached_with_quality(
            &self.cache,
            sample,
            &decoded,
            self.target_rate.get(),
            self.resample_quality.get(),
        )?;
        self.cache.record_file_verified(path, &sample.sha256);
        Ok(prepared)
    }
}

impl oxitone_mixer::effects::space::convolver::ImpulseProvider for SampleStore {
    fn impulse(
        &self,
        sample_id: &str,
    ) -> Result<oxitone_mixer::effects::space::convolver::Impulse, OxitoneError> {
        let sample = self.get_prepared(sample_id).ok_or_else(|| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                "impulse sample is unavailable",
                "effect.resources.impulse",
            )
        })?;
        let first = sample
            .channels
            .first()
            .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "impulse has no channels"))?;
        let max_frames = oxitone_mixer::effects::space::convolver::max_impulse_frames_for_rate(
            f64::from(sample.sample_rate),
        );
        if first.is_empty() || first.len() > max_frames {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("impulse must contain 1..{max_frames} resampled frames"),
                "effect.resources.impulse",
            ));
        }
        let right = sample.channels.get(1).unwrap_or(first);
        let src_sr = sample.metadata.source_sample_rate;
        let dst_sr = sample.sample_rate;
        let channels = if src_sr > 0 && dst_sr > 0 && src_sr != dst_sr {
            let scale = (f64::from(src_sr) / f64::from(dst_sr)) as f32;
            [
                first.iter().map(|&v| v * scale).collect(),
                right.iter().map(|&v| v * scale).collect(),
            ]
        } else {
            [first.clone(), right.clone()]
        };
        Ok(oxitone_mixer::effects::space::convolver::Impulse {
            channels,
            sample_rate: sample.sample_rate as f64,
        })
    }

    fn prepared_sample(&self, sample_id: &str) -> Result<Arc<PreparedSample>, OxitoneError> {
        self.get_prepared(sample_id).ok_or_else(|| {
            OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                format!("prepared sample {sample_id:?} is unavailable"),
            )
        })
    }
}
