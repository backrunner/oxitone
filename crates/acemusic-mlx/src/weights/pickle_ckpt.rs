//! Zero-PyTorch ZIP `.ckpt` state_dict extractor and strided tensor reader.

use std::collections::BTreeMap;
use std::path::Path;

use half::{bf16, f16};

use super::pickle_vm::{parse_pickle_root, PVal};
pub use super::pickle_vm::{CkptTensorDesc, StorageKind};
use super::zip_reader::MappedZipArchive;
use crate::metal::{StemError, StemResult};

pub struct TorchCkptArchive {
    zip: MappedZipArchive,
    data_prefix: String,
    pub tensors: BTreeMap<String, CkptTensorDesc>,
}

impl TorchCkptArchive {
    pub fn open(path: &Path) -> StemResult<Self> {
        let zip = MappedZipArchive::open(path)?;
        let pkl_name = zip
            .entry_names()
            .find(|n| n.ends_with("data.pkl"))
            .ok_or_else(|| StemError::Weights(format!("No data.pkl inside {}", path.display())))?
            .to_string();
        let data_prefix = pkl_name.trim_end_matches("data.pkl").to_string();
        let pkl_bytes = zip.read_entry(&pkl_name)?;

        let root = parse_pickle_root(&pkl_bytes)?;
        let tensors = extract_state_dict(root)?;
        Ok(Self {
            zip,
            data_prefix,
            tensors,
        })
    }

    /// Materialize a tensor from the ZIP archive into contiguous row-major `f32` values.
    pub fn read_tensor_f32(&self, desc: &CkptTensorDesc) -> StemResult<Vec<f32>> {
        let entry_path = format!("{}data/{}", self.data_prefix, desc.storage_key);
        let raw = self.zip.read_entry(&entry_path)?;
        let elem_sz = desc.storage_kind.elem_bytes();
        let total_elems: usize = desc.shape.iter().copied().product::<usize>().max(1);

        let read_elem = |elem_idx: usize| -> f32 {
            let byte_off = elem_idx * elem_sz;
            if byte_off + elem_sz > raw.len() {
                return 0.0;
            }
            match desc.storage_kind {
                StorageKind::F32 => {
                    f32::from_le_bytes(raw[byte_off..byte_off + 4].try_into().unwrap())
                }
                StorageKind::F16 => f16::from_le_bytes([raw[byte_off], raw[byte_off + 1]]).to_f32(),
                StorageKind::BF16 => {
                    bf16::from_le_bytes([raw[byte_off], raw[byte_off + 1]]).to_f32()
                }
                StorageKind::F64 => {
                    f64::from_le_bytes(raw[byte_off..byte_off + 8].try_into().unwrap()) as f32
                }
                StorageKind::Other(_) => 0.0,
            }
        };

        if desc.shape.is_empty() {
            return Ok(vec![read_elem(desc.storage_offset)]);
        }

        let mut expected_stride = vec![1usize; desc.shape.len()];
        let mut run = 1usize;
        for d in (0..desc.shape.len()).rev() {
            expected_stride[d] = run;
            run *= desc.shape[d].max(1);
        }

        let mut out = Vec::with_capacity(total_elems);
        if desc.stride == expected_stride {
            for i in 0..total_elems {
                out.push(read_elem(desc.storage_offset + i));
            }
            return Ok(out);
        }

        let ndim = desc.shape.len();
        let mut coords = vec![0usize; ndim];
        for _ in 0..total_elems {
            let mut idx = desc.storage_offset;
            for axis in 0..ndim {
                idx += coords[axis] * desc.stride[axis];
            }
            out.push(read_elem(idx));
            for axis in (0..ndim).rev() {
                coords[axis] += 1;
                if coords[axis] < desc.shape[axis] {
                    break;
                }
                coords[axis] = 0;
            }
        }
        Ok(out)
    }
}

fn extract_state_dict(root: PVal) -> StemResult<BTreeMap<String, CkptTensorDesc>> {
    let mut pairs = match root {
        PVal::Dict(d) => d,
        _ => {
            return Err(StemError::Weights(
                "Unexpected non-dict root in data.pkl".into(),
            ))
        }
    };
    for candidate in ["state_dict", "model", "model_state_dict"] {
        if let Some(pos) = pairs
            .iter()
            .position(|(k, v)| k == candidate && matches!(v, PVal::Dict(_)))
        {
            if let (_, PVal::Dict(inner)) = pairs.swap_remove(pos) {
                pairs = inner;
                break;
            }
        }
    }

    let mut out = BTreeMap::new();
    for (mut key, val) in pairs {
        if let PVal::Tensor(desc) = val {
            for prefix in ["module.", "model."] {
                if let Some(stripped) = key.strip_prefix(prefix) {
                    key = stripped.to_string();
                }
            }
            out.insert(key, desc);
        }
    }
    Ok(out)
}
