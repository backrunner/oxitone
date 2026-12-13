//! Overlap-add chunked inference and silent-stem RMS metering (`<-60 dBFS`) for BS-RoFormer.

use super::roformer_forward::BsRoformerMetal;
use crate::metal::{MetalContext, StemError, StemResult};

pub const SILENT_RMS_DBFS: f64 = -60.0;

pub fn rms_dbfs(stereo_ch_first: &[f32]) -> f64 {
    if stereo_ch_first.is_empty() {
        return -200.0;
    }
    let sum_sq: f64 = stereo_ch_first
        .iter()
        .map(|&v| {
            let d = v as f64;
            d * d
        })
        .sum();
    let rms = ((sum_sq / (stereo_ch_first.len() as f64)) + 1e-20).sqrt();
    20.0 * rms.max(1e-10).log10()
}

/// Overlap-add chunked separation over stereo `audio_44k` `[2, total_samples]` -> `Vec<Vec<f32>>` (`[out_stems][2 * total_samples]`).
#[allow(clippy::too_many_arguments)]
pub fn chunked_separate(
    ctx: &MetalContext,
    model: &mut BsRoformerMetal,
    audio_44k: &[f32],
    total_samples: usize,
    chunk_size: usize,
    num_overlap: usize,
    active_stems: Option<&[usize]>,
    fold_groups_local: Option<&[Vec<usize>]>,
    mut on_progress: Option<&mut dyn FnMut(usize, usize)>,
    is_cancelled: Option<&dyn Fn() -> bool>,
) -> StemResult<Vec<Vec<f32>>> {
    assert_eq!(audio_44k.len(), 2 * total_samples);

    if total_samples <= chunk_size {
        if is_cancelled.is_some_and(|f| f()) {
            return Err(StemError::Cancelled);
        }
        let padded_len = total_samples.max(4096);
        let mut single = vec![0.0_f32; 2 * padded_len];
        single[..total_samples].copy_from_slice(&audio_44k[..total_samples]);
        single[padded_len..padded_len + total_samples]
            .copy_from_slice(&audio_44k[total_samples..2 * total_samples]);

        let (out_stems, raw) =
            model.separate_chunk(ctx, &single, padded_len, active_stems, fold_groups_local)?;
        if let Some(cb) = on_progress.as_mut() {
            cb(1, 1);
        }

        let mut stems = Vec::with_capacity(out_stems);
        for s in 0..out_stems {
            let base = s * 2 * padded_len;
            let mut wav = Vec::with_capacity(2 * total_samples);
            wav.extend_from_slice(&raw[base..base + total_samples]);
            wav.extend_from_slice(&raw[base + padded_len..base + padded_len + total_samples]);
            stems.push(wav);
        }
        return Ok(stems);
    }

    let step = chunk_size / num_overlap.max(1);
    let fade_len = chunk_size.saturating_sub(step);
    let mut base_window = vec![1.0_f32; chunk_size];
    if num_overlap > 1 && fade_len > 1 {
        let denom = (fade_len - 1) as f32;
        for i in 0..fade_len {
            let w = (i as f32) / denom;
            base_window[i] = w;
            base_window[chunk_size - fade_len + i] = 1.0 - w;
        }
    }

    let mut positions: Vec<usize> = (0..total_samples.saturating_sub(chunk_size) + step)
        .step_by(step)
        .collect();
    if positions.is_empty() {
        positions.push(0);
    }
    if *positions.last().unwrap() + chunk_size < total_samples {
        positions.push(total_samples - chunk_size);
    }

    let mut acc_stems: Vec<Vec<f32>> = Vec::new();
    let mut acc_weight = vec![0.0_f32; total_samples];
    let mut chunk_buf = vec![0.0_f32; 2 * chunk_size];

    for (idx, &start) in positions.iter().enumerate() {
        if is_cancelled.is_some_and(|f| f()) {
            return Err(StemError::Cancelled);
        }
        let end = (start + chunk_size).min(total_samples);
        let valid_len = end - start;
        chunk_buf.fill(0.0);
        chunk_buf[..valid_len].copy_from_slice(&audio_44k[start..end]);
        chunk_buf[chunk_size..chunk_size + valid_len]
            .copy_from_slice(&audio_44k[total_samples + start..total_samples + end]);

        let (out_stems, raw) =
            model.separate_chunk(ctx, &chunk_buf, chunk_size, active_stems, fold_groups_local)?;
        if acc_stems.is_empty() {
            acc_stems = vec![vec![0.0_f32; 2 * total_samples]; out_stems];
        }

        let mut win = base_window[..valid_len].to_vec();
        if idx == 0 && fade_len > 0 {
            for v in win.iter_mut().take(fade_len.min(valid_len)) {
                *v = 1.0;
            }
        }
        if idx + 1 == positions.len() && valid_len == chunk_size && fade_len > 0 {
            for v in win.iter_mut().skip(chunk_size - fade_len) {
                *v = 1.0;
            }
        }

        for (i, &w) in win.iter().enumerate() {
            acc_weight[start + i] += w;
        }
        for (s, acc) in acc_stems.iter_mut().enumerate() {
            let s_base = s * 2 * chunk_size;
            for (i, &w) in win.iter().enumerate() {
                acc[start + i] += raw[s_base + i] * w;
                acc[total_samples + start + i] += raw[s_base + chunk_size + i] * w;
            }
        }
        if let Some(cb) = on_progress.as_mut() {
            cb(idx + 1, positions.len());
        }
    }

    for acc in &mut acc_stems {
        for i in 0..total_samples {
            let inv = 1.0 / acc_weight[i].max(1e-6);
            acc[i] *= inv;
            acc[total_samples + i] *= inv;
        }
    }
    Ok(acc_stems)
}
