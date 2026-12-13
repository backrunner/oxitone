//! Zero-copy memory-mapped `.safetensors` reader and atomic `.safetensors` writer.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use half::{bf16, f16};
use memmap2::Mmap;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::metal::{StemError, StemResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TensorDtype {
    F16,
    BF16,
    F32,
}

impl TensorDtype {
    fn from_tag(tag: &str) -> StemResult<Self> {
        match tag {
            "F16" => Ok(Self::F16),
            "BF16" => Ok(Self::BF16),
            "F32" => Ok(Self::F32),
            other => Err(StemError::Weights(format!(
                "Unsupported safetensors dtype: {other}"
            ))),
        }
    }

    pub fn as_tag(self) -> &'static str {
        match self {
            Self::F16 => "F16",
            Self::BF16 => "BF16",
            Self::F32 => "F32",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TensorMeta {
    pub dtype: TensorDtype,
    pub shape: Vec<usize>,
    pub data_start: usize,
    pub data_end: usize,
}

#[derive(Deserialize)]
struct RawTensorEntry {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: [usize; 2],
}

pub struct SafetensorsFile {
    mmap: Mmap,
    body_offset: usize,
    tensors: BTreeMap<String, TensorMeta>,
}

impl SafetensorsFile {
    pub fn open(path: &Path) -> StemResult<Self> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        if mmap.len() < 8 {
            return Err(StemError::Weights(format!(
                "Truncated safetensors file: {}",
                path.display()
            )));
        }
        let header_len = u64::from_le_bytes(mmap[0..8].try_into().unwrap()) as usize;
        let body_offset = 8usize
            .checked_add(header_len)
            .filter(|&end| end <= mmap.len())
            .ok_or_else(|| StemError::Weights("Invalid safetensors header length".into()))?;

        let raw_map: BTreeMap<String, Value> = serde_json::from_slice(&mmap[8..body_offset])
            .map_err(|e| StemError::Weights(format!("Invalid safetensors JSON header: {e}")))?;

        let mut tensors = BTreeMap::new();
        for (name, val) in raw_map {
            if name == "__metadata__" {
                continue;
            }
            let entry: RawTensorEntry = serde_json::from_value(val)
                .map_err(|e| StemError::Weights(format!("Bad tensor entry {name}: {e}")))?;
            let dtype = TensorDtype::from_tag(&entry.dtype)?;
            let [start, end] = entry.data_offsets;
            if start > end || body_offset + end > mmap.len() {
                return Err(StemError::Weights(format!(
                    "Out-of-bounds offsets for tensor {name}"
                )));
            }
            tensors.insert(
                name,
                TensorMeta {
                    dtype,
                    shape: entry.shape,
                    data_start: start,
                    data_end: end,
                },
            );
        }

        Ok(Self {
            mmap,
            body_offset,
            tensors,
        })
    }

    pub fn len(&self) -> usize {
        self.tensors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tensors.is_empty()
    }

    pub fn meta(&self, name: &str) -> StemResult<&TensorMeta> {
        self.tensors
            .get(name)
            .ok_or_else(|| StemError::Weights(format!("Missing safetensors key: {name}")))
    }

    pub fn raw_bytes(&self, name: &str) -> StemResult<&[u8]> {
        let m = self.meta(name)?;
        Ok(&self.mmap[self.body_offset + m.data_start..self.body_offset + m.data_end])
    }

    pub fn read_f32_vec(&self, name: &str) -> StemResult<(Vec<usize>, Vec<f32>)> {
        let m = self.meta(name)?;
        let bytes = self.raw_bytes(name)?;
        let out = match m.dtype {
            TensorDtype::F32 => bytes
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect(),
            TensorDtype::F16 => bytes
                .chunks_exact(2)
                .map(|c| f16::from_le_bytes([c[0], c[1]]).to_f32())
                .collect(),
            TensorDtype::BF16 => bytes
                .chunks_exact(2)
                .map(|c| bf16::from_le_bytes([c[0], c[1]]).to_f32())
                .collect(),
        };
        Ok((m.shape.clone(), out))
    }

    pub fn read_f16_vec(&self, name: &str) -> StemResult<(Vec<usize>, Vec<f16>)> {
        let m = self.meta(name)?;
        let bytes = self.raw_bytes(name)?;
        let out = match m.dtype {
            TensorDtype::F16 => bytes
                .chunks_exact(2)
                .map(|c| f16::from_le_bytes([c[0], c[1]]))
                .collect(),
            TensorDtype::F32 => bytes
                .chunks_exact(4)
                .map(|c| f16::from_f32(f32::from_le_bytes([c[0], c[1], c[2], c[3]])))
                .collect(),
            TensorDtype::BF16 => bytes
                .chunks_exact(2)
                .map(|c| f16::from_f32(bf16::from_le_bytes([c[0], c[1]]).to_f32()))
                .collect(),
        };
        Ok((m.shape.clone(), out))
    }
}

pub struct OutTensor {
    pub dtype: TensorDtype,
    pub shape: Vec<usize>,
    pub data: Vec<u8>,
}

pub fn write_safetensors_atomic(
    path: &Path,
    tensors: &BTreeMap<String, OutTensor>,
) -> StemResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut header_map = serde_json::Map::with_capacity(tensors.len());
    let mut offset = 0usize;
    for (name, tensor) in tensors {
        let next = offset + tensor.data.len();
        header_map.insert(
            name.clone(),
            json!({
                "dtype": tensor.dtype.as_tag(),
                "shape": tensor.shape,
                "data_offsets": [offset, next],
            }),
        );
        offset = next;
    }

    let mut header_bytes = serde_json::to_vec(&Value::Object(header_map))
        .map_err(|e| StemError::Weights(e.to_string()))?;
    while header_bytes.len() % 8 != 0 {
        header_bytes.push(b' ');
    }

    let tmp_path = path.with_extension(format!("tmp-{}.safetensors", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let file = File::create(&tmp_path)?;
        let mut writer = BufWriter::with_capacity(1024 * 1024, file);
        writer.write_all(&(header_bytes.len() as u64).to_le_bytes())?;
        writer.write_all(&header_bytes)?;
        for tensor in tensors.values() {
            writer.write_all(&tensor.data)?;
        }
        writer.flush()?;
        let inner = writer.into_inner().map_err(|e| e.into_error())?;
        inner.sync_all()?;
        std::fs::rename(&tmp_path, path)
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    write_res?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/weights_io.rs"]
mod tests;
