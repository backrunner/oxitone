//! Imported sample assets. The instance keeps each asset's encoded bytes and
//! decodes PCM only when the prepared-sample cache has no entry for it, so a
//! compiled project holds one float copy per sample instead of two.
use oxitone_core::{codes, wire::SampleFormat, wire::SampleRef, OxitoneError};
use oxitone_samples::{decode_bytes, prepare_cached, CacheKey, PreparedSample, SampleCache};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct ImportedAsset {
    bytes: Vec<u8>,
    format: SampleFormat,
    sample_rate: u32,
    channels: usize,
    frames: u64,
}

impl ImportedAsset {
    /// Decodes once to validate the bytes and read their metadata, then drops the PCM.
    pub fn import(
        bytes: &[u8],
        format: SampleFormat,
    ) -> Result<(String, Self, Value), OxitoneError> {
        let decoded = decode_bytes(bytes, format)?;
        let asset = Self {
            bytes: bytes.to_vec(),
            format,
            sample_rate: decoded.sample_rate,
            channels: decoded.channels.len(),
            frames: decoded.frames(),
        };
        let sha256 = decoded.metadata.sha256;
        let info = json!({ "sha256": sha256, "format": format, "sampleRate": asset.sample_rate,
            "channels": asset.channels, "frames": asset.frames.to_string() });
        Ok((sha256, asset, info))
    }

    pub(crate) fn validate(&self, sample: &SampleRef) -> Result<(), OxitoneError> {
        if self.sample_rate != sample.sample_rate
            || self.frames != sample.frames
            || self.channels != sample.channels as usize
            || self.format != sample.format
        {
            return Err(OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                format!("sample metadata mismatch: {}", sample.id),
            ));
        }
        Ok(())
    }

    /// Called after the whole project's metadata and memory requirements are checked.
    pub(crate) fn prepare(
        &self,
        cache: &SampleCache,
        sample: &SampleRef,
        sample_rate: u32,
    ) -> Result<Arc<PreparedSample>, OxitoneError> {
        if let Some(hit) = cache.get(&CacheKey::new(sample, sample_rate)?) {
            return Ok(hit);
        }
        let decoded = decode_bytes(&self.bytes, self.format)?;
        prepare_cached(cache, sample, &decoded, sample_rate)
    }
}
