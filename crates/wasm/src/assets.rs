//! Imported sample assets. The instance keeps each asset's encoded bytes and
//! decodes PCM only when the prepared-sample cache has no entry for it, so a
//! compiled project holds one float copy per sample instead of two.
use crate::capacity::remaining_bytes;
use oxitone_core::{codes, wire::SampleFormat, wire::SampleRef, OxitoneError};
use oxitone_samples::{
    decode_bytes_with_limit, prepare_cached, sample_info, CacheKey, PreparedSample, SampleCache,
};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::sync::Arc;

pub struct ImportedAsset {
    bytes: Vec<u8>,
    format: SampleFormat,
    sample_rate: u32,
    channels: usize,
    pub(super) source_channels: u8,
    frames: u64,
}

impl ImportedAsset {
    /// Decodes once to validate the bytes and read their metadata, then drops the PCM.
    pub fn import(
        bytes: Cow<'_, [u8]>,
        format: SampleFormat,
    ) -> Result<(String, Self, Value), OxitoneError> {
        let decoded = decode_bytes_with_limit(&bytes, format, remaining_bytes())?;
        let info = sample_info(&decoded);
        drop(decoded);
        let encoded = match bytes {
            Cow::Owned(encoded) => encoded,
            Cow::Borrowed(input) => {
                let mut encoded = Vec::new();
                encoded.try_reserve_exact(input.len()).map_err(|_| {
                    OxitoneError::new(
                        codes::BUDGET_EXCEEDED,
                        "insufficient memory for imported bytes",
                    )
                })?;
                encoded.extend_from_slice(input);
                encoded
            }
        };
        let asset = Self {
            bytes: encoded,
            format,
            sample_rate: info.sample_rate,
            channels: usize::from(info.channels),
            source_channels: info.source_channels,
            frames: info.frames,
        };
        let value = json!(info);
        Ok((info.sha256, asset, value))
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
        let decoded = decode_bytes_with_limit(&self.bytes, self.format, remaining_bytes())?;
        prepare_cached(cache, sample, &decoded, sample_rate)
    }
}
