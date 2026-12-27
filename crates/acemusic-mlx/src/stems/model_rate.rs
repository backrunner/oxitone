//! Convert the source to the separator clock, retaining the inverse ratio.
use crate::metal::dsp_ops::gpu_resample_rational;
use crate::metal::{MetalContext, StemResult};

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

pub(super) fn to_model_rate(
    ctx: &MetalContext,
    pcm: &[f32],
    frames: usize,
    rate: u32,
) -> StemResult<(Vec<f32>, usize, usize, usize)> {
    const MODEL_RATE: u32 = 44_100;
    if rate == 0 || frames == 0 || frames.checked_mul(2) != Some(pcm.len()) {
        return Err(crate::metal::StemError::Audio(
            "invalid stereo frames or rate".into(),
        ));
    }
    if rate == MODEL_RATE {
        return Ok((pcm.to_vec(), frames, 1, 1));
    }
    let gcd = gcd_u32(MODEL_RATE, rate);
    let up = (MODEL_RATE / gcd) as usize;
    let down = (rate / gcd) as usize;
    let len = usize::try_from((frames as u128 * up as u128 + (down / 2) as u128) / down as u128)
        .map_err(|_| crate::metal::StemError::Audio("resampled frame count overflow".into()))?
        .max(2048);
    let converted = gpu_resample_rational(ctx, pcm, 2, frames, up, down, Some(len))?;
    Ok((converted, len, down, up))
}

#[cfg(test)]
#[path = "../../tests/unit/model_rate.rs"]
mod tests;
