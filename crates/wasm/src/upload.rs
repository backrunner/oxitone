//! Control-only sample staging. The memory ABI still transfers at most 64
//! MiB per call. A completed upload moves directly into the asset store.
use crate::assets::ImportedAsset;
use crate::capacity::remaining_bytes;
use crate::engine::{invalid, Engine};
use oxitone_core::{
    codes,
    digest::sha256_text,
    wire::{SampleFormat, SampleInfo},
    OxitoneError,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::borrow::Cow;

pub(crate) const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_WAV_PCM_BYTES: usize = 256 * 1024 * 1024;
const MAX_SAMPLE_BYTES: usize = MAX_WAV_PCM_BYTES + 44;

pub(crate) struct Upload {
    format: SampleFormat,
    total: usize,
    data: Vec<u8>,
    inspection: Option<(SampleInfo, Sha256)>,
}

impl Engine {
    pub(crate) fn store_sample(
        &mut self,
        bytes: Cow<'_, [u8]>,
        format: SampleFormat,
    ) -> Result<Value, OxitoneError> {
        let (sha256, asset, info) = ImportedAsset::import(bytes, format)?;
        self.assets.insert(sha256, asset);
        Ok(info)
    }

    pub(crate) fn import_chunk(
        &mut self,
        chunk: &[u8],
        format: SampleFormat,
        offset: usize,
        total: usize,
    ) -> Result<Value, OxitoneError> {
        self.append_chunk(chunk, format, offset, total, None)
    }

    pub(crate) fn stage_chunk(
        &mut self,
        chunk: &[u8],
        info: SampleInfo,
        offset: usize,
        total: usize,
    ) -> Result<Value, OxitoneError> {
        self.append_chunk(chunk, info.format, offset, total, Some(info))
    }

    fn append_chunk(
        &mut self,
        chunk: &[u8],
        format: SampleFormat,
        offset: usize,
        total: usize,
        inspection: Option<SampleInfo>,
    ) -> Result<Value, OxitoneError> {
        // Take before validation. A failed append must not leave a large
        // incomplete buffer in the engine or let a later chunk complete it.
        let previous = self.upload.take();
        if total > MAX_SAMPLE_BYTES {
            return Err(OxitoneError::new(
                codes::BUDGET_EXCEEDED,
                "Wasm sample exceeds upload limit",
            ));
        }
        if chunk.is_empty()
            || chunk.len() > MAX_INPUT_BYTES
            || chunk.len() > total.saturating_sub(offset)
        {
            return Err(invalid("invalid sample chunk size or offset"));
        }
        let mut upload = if offset == 0 {
            drop(previous);
            let mut data = Vec::new();
            if total > remaining_bytes() || data.try_reserve_exact(total).is_err() {
                return Err(OxitoneError::new(
                    codes::BUDGET_EXCEEDED,
                    "insufficient memory for sample upload",
                ));
            }
            Upload {
                format,
                total,
                data,
                inspection: inspection.map(|info| (info, Sha256::new())),
            }
        } else {
            let pending = previous.ok_or_else(|| invalid("no pending sample upload"))?;
            if pending.data.len() != offset
                || pending.total != total
                || pending.format != format
                || pending.inspection.as_ref().map(|(info, _)| info) != inspection.as_ref()
            {
                return Err(invalid("sample chunk does not match pending upload"));
            }
            pending
        };
        if let Some((_, digest)) = &mut upload.inspection {
            digest.update(chunk);
        }
        upload.data.extend_from_slice(chunk);
        if upload.data.len() < total {
            self.upload = Some(upload);
            return Ok(Value::Null);
        }
        let Some((info, digest)) = upload.inspection else {
            return self.store_sample(Cow::Owned(upload.data), format);
        };
        let hash = sha256_text(digest.finalize());
        if hash != info.sha256 {
            return Err(OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                "staged sample digest mismatch",
            ));
        }
        let asset = ImportedAsset::stage(upload.data, info, self.assets.get(&hash))?;
        self.assets.insert(hash.clone(), asset);
        Ok(Value::String(hash))
    }
}

#[cfg(test)]
#[path = "../tests/unit/upload.rs"]
mod tests;
