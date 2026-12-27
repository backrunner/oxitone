//! Convert separated anchors back to the input clock, then preserve the mix
//! against the actual delivered (post-conversion and post-pruning) planes.
use super::apportion::{
    add_waves, batch_resample_to_orig, make_stem, resample_single_to_orig, subtract_mix,
};
use super::chunking::{rms_dbfs, SILENT_RMS_DBFS};
use super::{SeparatedStem, StemMode};
use crate::metal::{MetalContext, StemError, StemResult};
use std::collections::HashMap;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_anchors(
    ctx: &MetalContext,
    anchors: &[Vec<f32>; 4],
    mix_stereo_ch_first: &[f32],
    len_44k: usize,
    sample_rate: u32,
    (up_to_orig, down_to_orig): (usize, usize),
    mode: StemMode,
    preserve_mix_residual: bool,
) -> StemResult<Vec<SeparatedStem>> {
    let orig_samples = mix_stereo_ch_first.len() / 2;
    let [drums_44k, bass_44k, other_44k, vocals_44k] = anchors;
    if mode == StemMode::TwoStem {
        let v_out = resample_single_to_orig(
            ctx,
            vocals_44k,
            len_44k,
            orig_samples,
            sample_rate,
            up_to_orig,
            down_to_orig,
        )?;
        let i_out = if preserve_mix_residual {
            subtract_mix(mix_stereo_ch_first, &[&v_out])
        } else {
            let sum_44k = add_waves(&[drums_44k, bass_44k, other_44k]);
            resample_single_to_orig(
                ctx,
                &sum_44k,
                len_44k,
                orig_samples,
                sample_rate,
                up_to_orig,
                down_to_orig,
            )?
        };
        return Ok(vec![
            make_stem("Vocals", v_out),
            make_stem("Instrumental", i_out),
        ]);
    }

    {
        let mut batch_in = vec![
            ("Vocals", vocals_44k.as_slice()),
            ("Drums", drums_44k.as_slice()),
            ("Bass", bass_44k.as_slice()),
        ];
        if !preserve_mix_residual {
            batch_in.push(("Other", other_44k.as_slice()));
        }
        let mut map = batch_resample_to_orig(
            ctx,
            &batch_in,
            len_44k,
            orig_samples,
            sample_rate,
            up_to_orig,
            down_to_orig,
        )?;
        let (v_out, d_out, b_out) = (
            map.remove("Vocals").unwrap(),
            map.remove("Drums").unwrap(),
            map.remove("Bass").unwrap(),
        );
        let o_out = if preserve_mix_residual {
            subtract_mix(mix_stereo_ch_first, &[&v_out, &d_out, &b_out])
        } else {
            map.remove("Other").unwrap()
        };
        Ok(vec![
            make_stem("Vocals", v_out),
            make_stem("Drums", d_out),
            make_stem("Bass", b_out),
            make_stem("Other", o_out),
        ])
    }
}

fn residual(mix: &[f32], active: &[SeparatedStem]) -> Vec<f32> {
    let parts: Vec<_> = active
        .iter()
        .map(|s| s.pcm_stereo_ch_first.as_slice())
        .collect();
    subtract_mix(mix, &parts)
}

pub(super) fn finish_groups(
    mut groups: HashMap<&'static str, Vec<f32>>,
    order: &[&str],
    mix: &[f32],
    prune_silent: bool,
    preserve_mix_residual: bool,
) -> StemResult<Vec<SeparatedStem>> {
    let mut active = Vec::with_capacity(order.len());
    let mut take = |name: &str| {
        groups
            .remove(name)
            .filter(|v| v.len() == mix.len())
            .ok_or_else(|| {
                StemError::Audio(format!("missing or incomplete separator group {name}"))
            })
    };
    for &name in order {
        if name == "FX / Other" {
            continue;
        }
        let stem = make_stem(name, take(name)?);
        if !prune_silent || stem.rms_dbfs >= SILENT_RMS_DBFS {
            active.push(stem);
        }
    }
    let fx = if preserve_mix_residual {
        // Avoid a float32 intermediate sum that can erase low-level parts.
        residual(mix, &active)
    } else {
        take("__other_rem__")?
    };
    let fx = make_stem("FX / Other", fx);
    if !prune_silent || fx.rms_dbfs >= SILENT_RMS_DBFS || active.is_empty() {
        active.push(fx);
    } else if preserve_mix_residual {
        if let Some((last, rest)) = active.split_last_mut() {
            last.pcm_stereo_ch_first = residual(mix, rest);
            last.rms_dbfs = rms_dbfs(&last.pcm_stereo_ch_first);
        }
    }
    Ok(active)
}

#[cfg(test)]
#[path = "../../tests/unit/delivery.rs"]
mod tests;
