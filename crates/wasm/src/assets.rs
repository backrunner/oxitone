//! Imported sample assets. The instance keeps each asset's encoded bytes and
//! decodes PCM only when the prepared-sample cache has no entry for it, so a
//! compiled project holds one float copy per sample instead of two.
use crate::capacity::remaining_bytes;
use oxitone_core::{
    codes,
    version::check_protocol_version,
    wire::{SampleFormat, SampleInfo, SampleRef},
    OxitoneError,
};
use oxitone_samples::{
    decode_bytes_with_limit, decode_pcm_bytes, prepare_with_quality, sample_info, CacheKey,
    PreparedSample, SampleCache,
};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::sync::Arc;

pub struct ImportedAsset {
    bytes: Vec<u8>,
    pub(super) info: SampleInfo,
}

fn same_container(first: SampleFormat, second: SampleFormat) -> bool {
    first == second
        || matches!(
            (first, second),
            (SampleFormat::M4a, SampleFormat::Mp4) | (SampleFormat::Mp4, SampleFormat::M4a)
        )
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
        let value = json!(info);
        Ok((
            info.sha256.clone(),
            Self {
                bytes: encoded,
                info,
            },
            value,
        ))
    }

    /// The inspector runs in a separate instance. The producer verifies the
    /// byte digest during transfer, then checks decoded metadata before use.
    pub(crate) fn stage(
        bytes: Vec<u8>,
        info: SampleInfo,
        previous: Option<&Self>,
    ) -> Result<Self, OxitoneError> {
        check_protocol_version(&info.protocol_version)?;
        if info.frames == 0
            || info.sample_rate == 0
            || info.channels == 0
            || info.channels != info.source_channels.min(2)
        {
            return Err(OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                "invalid staged sample metadata",
            ));
        }
        if let Some(asset) = previous {
            let mut known = asset.info.clone();
            if same_container(known.format, info.format) {
                known.format = info.format;
            }
            if known != info {
                return Err(OxitoneError::new(
                    codes::ASSET_UNAVAILABLE,
                    "conflicting staged sample metadata",
                ));
            }
        }
        if decode_pcm_bytes(info.frames, info.source_channels) > remaining_bytes() as u128 {
            return Err(OxitoneError::new(
                codes::BUDGET_EXCEEDED,
                "decoded PCM exceeds available memory",
            ));
        }
        Ok(Self { bytes, info })
    }

    pub(crate) fn validate(&self, sample: &SampleRef) -> Result<(), OxitoneError> {
        if self.info.sample_rate != sample.sample_rate
            || self.info.frames != sample.frames
            || self.info.channels != sample.channels
            || !same_container(self.info.format, sample.format)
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
        key: CacheKey,
    ) -> Result<Arc<PreparedSample>, OxitoneError> {
        if let Some(hit) = cache.get(&key) {
            return Ok(hit);
        }
        let decoded = decode_bytes_with_limit(&self.bytes, self.info.format, remaining_bytes())?;
        if sample_info(&decoded) != self.info {
            return Err(OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                "decoded sample metadata mismatch",
            ));
        }
        let prepared = prepare_with_quality(
            sample,
            &decoded,
            key.target_sample_rate,
            key.resample_quality,
        )?;
        Ok(cache.insert(key, prepared))
    }
}
