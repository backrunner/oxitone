//! BS-RoFormer `.ckpt` -> head-pruned FP16 `.safetensors` converter and automatic weight downloader.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use half::f16;
use serde::Serialize;

use super::pickle_ckpt::TorchCkptArchive;
use super::safetensors_io::{write_safetensors_atomic, OutTensor, TensorDtype};
use crate::metal::{StemError, StemResult};
use crate::stems::taxonomy::{active_mega_instruments, ANCHOR_4_INSTRUMENTS, MEGA_53_INSTRUMENTS};

const ROFORMER_RELEASES: &[(&str, &str)] = &[
    (
        "anchor_4stem.yaml",
        "https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.12/config_bs_roformer_384_8_2_485100.yaml",
    ),
    (
        "anchor_4stem.ckpt",
        "https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.12/model_bs_roformer_ep_17_sdr_9.6568.ckpt",
    ),
    (
        "mega_53stem.yaml",
        "https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.21/mvsep_mega_model_bs_roformer_53_stems.yaml",
    ),
    (
        "mega_53stem.ckpt",
        "https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.21/mvsep_mega_model_bs_roformer_53_stems_v1.ckpt",
    ),
];

#[derive(Debug, Clone, Serialize)]
pub struct RoformerConvertMeta {
    pub instruments: Vec<String>,
    pub original_num_stems: usize,
    pub kept_num_stems: usize,
    pub dtype: &'static str,
    pub num_tensors: usize,
}

/// Convert a PyTorch BS-RoFormer `.ckpt` into an FP16 `.safetensors` bundle, optionally pruning unused stem heads.
pub fn convert_bs_roformer_to_safetensors(
    ckpt_path: &Path,
    out_safetensors: &Path,
    all_instruments: &[&str],
    keep_instruments: Option<&[&str]>,
    fp16: bool,
) -> StemResult<RoformerConvertMeta> {
    let ckpt = TorchCkptArchive::open(ckpt_path)?;
    let selected: Vec<&str> = match keep_instruments {
        Some(list) => list.to_vec(),
        None => all_instruments.to_vec(),
    };

    let mut index_map: HashMap<usize, usize> = HashMap::with_capacity(selected.len());
    for (new_idx, &inst) in selected.iter().enumerate() {
        let orig_idx = all_instruments
            .iter()
            .position(|&x| x == inst)
            .ok_or_else(|| StemError::Weights(format!("Unknown instrument head: {inst}")))?;
        index_map.insert(orig_idx, new_idx);
    }

    let mut output: BTreeMap<String, OutTensor> = BTreeMap::new();
    for (key, desc) in &ckpt.tensors {
        let mut target_key = key.clone();
        if let Some(rest) = key.strip_prefix("mask_estimators.") {
            let mut parts: Vec<&str> = rest.split('.').collect();
            if parts.is_empty() {
                continue;
            }
            let Ok(orig_idx) = parts[0].parse::<usize>() else {
                continue;
            };
            let Some(&mapped_idx) = index_map.get(&orig_idx) else {
                continue;
            };
            let mapped_str = mapped_idx.to_string();
            parts[0] = &mapped_str;
            target_key = format!("mask_estimators.{}", parts.join("."));
        }

        let vals = ckpt.read_tensor_f32(desc)?;
        let cast_fp16 = fp16 && desc.shape.len() >= 2 && !target_key.contains("rotary_embed");
        let (dtype, data) = if cast_fp16 {
            let mut bytes = Vec::with_capacity(vals.len() * 2);
            for v in vals {
                bytes.extend_from_slice(&f16::from_f32(v).to_le_bytes());
            }
            (TensorDtype::F16, bytes)
        } else {
            let mut bytes = Vec::with_capacity(vals.len() * 4);
            for v in vals {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            (TensorDtype::F32, bytes)
        };

        output.insert(
            target_key,
            OutTensor {
                dtype,
                shape: desc.shape.clone(),
                data,
            },
        );
    }

    write_safetensors_atomic(out_safetensors, &output)?;
    let meta = RoformerConvertMeta {
        instruments: selected.iter().map(|s| (*s).to_string()).collect(),
        original_num_stems: all_instruments.len(),
        kept_num_stems: selected.len(),
        dtype: if fp16 { "float16" } else { "float32" },
        num_tensors: output.len(),
    };
    let meta_path = out_safetensors.with_extension("meta.json");
    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|e| StemError::Weights(format!("meta json: {e}")))?;
    std::fs::write(meta_path, format!("{meta_json}\n"))?;
    Ok(meta)
}

/// Download ZFTurbo MIT BS-RoFormer checkpoints in pure Rust and convert to head-pruned FP16 `.safetensors`.
pub fn ensure_roformer_stem_weights(models_dir: &Path, keep_raw_ckpt: bool) -> StemResult<PathBuf> {
    let raw_dir = models_dir.join("stems-raw");
    let mlx_dir = models_dir.join("stems-mlx");
    std::fs::create_dir_all(&raw_dir)?;
    std::fs::create_dir_all(&mlx_dir)?;

    let anchor_st = mlx_dir.join("anchor_4stem_fp16.safetensors");
    let mega_st = mlx_dir.join("mega_suno_fp16.safetensors");
    if anchor_st.is_file() && mega_st.is_file() {
        return Ok(mlx_dir);
    }

    for &(filename, url) in ROFORMER_RELEASES {
        let dest = raw_dir.join(filename);
        if dest.is_file() && dest.metadata().map(|m| m.len() > 1024).unwrap_or(false) {
            continue;
        }
        eprintln!("[oxitone-acemusic-mlx] Downloading {filename} ...");
        acemusic_mlx::download_url_fast(url, &dest, None)
            .map_err(|e| StemError::Weights(e.to_string()))?;
    }

    if !anchor_st.is_file() {
        eprintln!(
            "[oxitone-acemusic-mlx] Converting 4-stem Anchor BS-RoFormer -> FP16 safetensors ..."
        );
        convert_bs_roformer_to_safetensors(
            &raw_dir.join("anchor_4stem.ckpt"),
            &anchor_st,
            ANCHOR_4_INSTRUMENTS,
            None,
            true,
        )?;
    }

    if !mega_st.is_file() {
        let active = active_mega_instruments();
        eprintln!(
            "[oxitone-acemusic-mlx] Pruning Mega-53 BS-RoFormer (53 -> {} Suno/DrumKit heads) -> FP16 safetensors ...",
            active.len()
        );
        convert_bs_roformer_to_safetensors(
            &raw_dir.join("mega_53stem.ckpt"),
            &mega_st,
            MEGA_53_INSTRUMENTS,
            Some(&active),
            true,
        )?;
    }

    if !keep_raw_ckpt {
        let _ = std::fs::remove_file(raw_dir.join("anchor_4stem.ckpt"));
        let _ = std::fs::remove_file(raw_dir.join("mega_53stem.ckpt"));
    }
    Ok(mlx_dir)
}
