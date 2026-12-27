//! Complex Wiener anchor apportionment, batch rational resampling, and exact mix residual arithmetic.

use std::collections::HashMap;

use super::chunking::rms_dbfs;
use super::separator::SeparatedStem;
use crate::metal::dsp_ops::{
    complex_wiener_apportion, gpu_istft_2048, gpu_resample_rational, gpu_stft_2048,
};
use crate::metal::{MetalContext, StemResult};

pub(super) fn make_stem(name: &str, wav: Vec<f32>) -> SeparatedStem {
    let db = rms_dbfs(&wav);
    SeparatedStem {
        name: name.to_string(),
        pcm_stereo_ch_first: wav,
        rms_dbfs: db,
    }
}

pub(super) fn add_waves(waves: &[&[f32]]) -> Vec<f32> {
    let len = waves.first().map(|w| w.len()).unwrap_or(0);
    (0..len)
        .map(|n| waves.iter().map(|w| f64::from(w[n])).sum::<f64>() as f32)
        .collect()
}

pub(super) fn subtract_mix(mix: &[f32], parts: &[&[f32]]) -> Vec<f32> {
    mix.iter()
        .enumerate()
        .map(|(n, &sample)| {
            parts
                .iter()
                .fold(f64::from(sample), |sum, p| sum - f64::from(p[n])) as f32
        })
        .collect()
}

pub(super) fn resample_single_to_orig(
    ctx: &MetalContext,
    wav_44k: &[f32],
    len_44k: usize,
    orig_len: usize,
    sample_rate: u32,
    up: usize,
    down: usize,
) -> StemResult<Vec<f32>> {
    if sample_rate == 44_100 {
        return Ok(wav_44k[..2 * orig_len].to_vec());
    }
    gpu_resample_rational(ctx, wav_44k, 2, len_44k, up, down, Some(orig_len))
}

pub(super) fn batch_resample_to_orig(
    ctx: &MetalContext,
    items: &[(&'static str, &[f32])],
    len_44k: usize,
    orig_len: usize,
    sample_rate: u32,
    up: usize,
    down: usize,
) -> StemResult<HashMap<&'static str, Vec<f32>>> {
    let mut out = HashMap::with_capacity(items.len());
    if sample_rate == 44_100 {
        for &(name, wav) in items {
            out.insert(name, wav[..2 * orig_len].to_vec());
        }
        return Ok(out);
    }
    let n = items.len();
    let mut stacked = Vec::with_capacity(n * 2 * len_44k);
    for &(_, wav) in items {
        stacked.extend_from_slice(wav);
    }
    let up_all = gpu_resample_rational(ctx, &stacked, n * 2, len_44k, up, down, Some(orig_len))?;
    let stride = 2 * orig_len;
    for (i, &(name, _)) in items.iter().enumerate() {
        out.insert(name, up_all[i * stride..(i + 1) * stride].to_vec());
    }
    Ok(out)
}

pub(super) fn apportion_on_anchor(
    ctx: &MetalContext,
    anchor_wav: &[f32],
    by_name_44k: &HashMap<&'static str, Vec<f32>>,
    sub_names: &[&'static str],
    len_44k: usize,
) -> StemResult<(HashMap<&'static str, Vec<f32>>, Vec<f32>)> {
    let (anc_spec, frames) = gpu_stft_2048(ctx, anchor_wav, 2, len_44k, 512)?;
    let mut raw_est_specs = Vec::with_capacity(sub_names.len() * anc_spec.len());
    for &name in sub_names {
        let (sub_spec, _) = gpu_stft_2048(ctx, &by_name_44k[name], 2, len_44k, 512)?;
        raw_est_specs.extend_from_slice(&sub_spec);
    }

    let (mut all_specs, res_spec) =
        complex_wiener_apportion(ctx, &anc_spec, &raw_est_specs, sub_names.len())?;
    all_specs.extend_from_slice(&res_spec);

    let n_out = sub_names.len() + 1;
    let wavs = gpu_istft_2048(ctx, &all_specs, n_out * 2, frames, len_44k, 512, false)?;
    let stride = 2 * len_44k;
    let mut parts = HashMap::with_capacity(sub_names.len());
    for (i, &name) in sub_names.iter().enumerate() {
        parts.insert(name, wavs[i * stride..(i + 1) * stride].to_vec());
    }
    let residual = wavs[sub_names.len() * stride..n_out * stride].to_vec();
    Ok((parts, residual))
}
