//! Control-only sample staging. The memory ABI still transfers at most 64
//! MiB per call. A completed upload moves directly into the asset store.
use crate::assets::ImportedAsset;
use crate::capacity::remaining_bytes;
use crate::engine::{invalid, Engine};
use oxitone_core::{codes, wire::SampleFormat, OxitoneError};
use serde_json::Value;
use std::borrow::Cow;

pub(crate) const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_WAV_PCM_BYTES: usize = 256 * 1024 * 1024;
const MAX_SAMPLE_BYTES: usize = MAX_WAV_PCM_BYTES + 44;

pub(crate) struct Upload {
    format: SampleFormat,
    total: usize,
    data: Vec<u8>,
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
            }
        } else {
            let pending = previous.ok_or_else(|| invalid("no pending sample upload"))?;
            if pending.data.len() != offset || pending.total != total || pending.format != format {
                return Err(invalid("sample chunk does not match pending upload"));
            }
            pending
        };
        upload.data.extend_from_slice(chunk);
        if upload.data.len() == total {
            self.store_sample(Cow::Owned(upload.data), format)
        } else {
            self.upload = Some(upload);
            Ok(Value::Null)
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/upload.rs"]
mod tests;
