//! Control-side preflight for the linear memory cap in scripts/build-wasm.mjs.
//! An impossible sample set must fail before growing the cache or replacing a graph.
//! Fragmentation, decoder scratch and the new graph can still require more memory.

use crate::assets::ImportedAsset;
use crate::engine::{invalid, Engine};
use oxitone_core::wire::{ProjectSnapshot, SampleRef};
use oxitone_core::{codes, rescale_frame, OxitoneError};
use oxitone_samples::{CacheKey, SampleCache};
use std::collections::HashSet;

const WASM_MEMORY_BYTES: u128 = 1024 * 1024 * 1024;

struct SampleBudget {
    resident: u128,
    pending: HashSet<CacheKey>,
}

impl SampleBudget {
    fn new(resident: usize) -> Self {
        Self {
            resident: resident as u128,
            pending: HashSet::new(),
        }
    }

    fn include(
        &mut self,
        cache: &SampleCache,
        sample: &SampleRef,
        rate: u32,
    ) -> Result<(), OxitoneError> {
        let key = CacheKey::new(sample, rate)?;
        if cache.get(&key).is_some() || !self.pending.insert(key) {
            return Ok(());
        }
        let edits = sample.edits.as_ref();
        let start = edits.and_then(|e| e.start_frame).unwrap_or(0);
        let end = edits.and_then(|e| e.end_frame).unwrap_or(sample.frames);
        if start >= end || end > sample.frames {
            return Err(invalid(format!("invalid sample trim: {}", sample.id)));
        }
        let frames = rescale_frame(end - start, sample.sample_rate, rate)
            .ok_or_else(|| invalid("invalid prepared sample length"))?
            .max(1);
        let frame_bytes = u128::from(sample.channels) * size_of::<f32>() as u128;
        self.resident += u128::from(frames) * frame_bytes;
        // prepare_with_quality holds the original decoded planes and the edited
        // source segment while constructing the target-rate float32 planes. Only
        // the latter remain resident for the next sample.
        let temporary = (u128::from(sample.frames) + u128::from(end - start)) * frame_bytes;
        if self.resident + temporary > WASM_MEMORY_BYTES {
            return Err(invalid(format!(
                "Sample preparation at {rate} Hz exceeds the 1 GiB Wasm memory limit. Reduce the sample set, trim the recordings or render natively."
            )));
        }
        Ok(())
    }
}

impl Engine {
    pub(crate) fn plan_samples(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> Result<Vec<&ImportedAsset>, OxitoneError> {
        // Existing allocations include imported bytes, the active graph, cached
        // PCM and the ABI payload. Native tests do not replace the host allocator.
        #[cfg(target_family = "wasm")]
        let live = crate::memory::live_bytes();
        #[cfg(not(target_family = "wasm"))]
        let live = 0;
        let mut budget = SampleBudget::new(live);
        let mut assets = Vec::with_capacity(snapshot.samples.len());
        for sample in &snapshot.samples {
            let asset = self
                .assets
                .get(&sample.sha256.to_ascii_lowercase())
                .ok_or_else(|| {
                    OxitoneError::new(
                        codes::ASSET_UNAVAILABLE,
                        format!("upload sample bytes before compile: {}", sample.id),
                    )
                })?;
            asset.validate(sample)?;
            budget.include(&self.cache, sample, snapshot.sample_rate)?;
            assets.push(asset);
        }
        Ok(assets)
    }
}

#[cfg(test)]
#[path = "../tests/unit/capacity.rs"]
mod tests;
