//! Offline sample-rate conversion built on the dsp windowed-sinc polyphase
//! resampler (quality target ≥ 100 dB SNR, `03-audio-runtime-spec.md`
//! §数值精度). Control thread only.

use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::resample::FixedRatePlan;

/// Resample one channel from `from_rate` to `to_rate` using the default
/// 256-tap kernel. Non-empty valid clips retain at least one frame.
pub fn resample_channel(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    resample_channel_with_quality(input, from_rate, to_rate, ResampleQuality::Sinc256)
}

/// Resample one channel from `from_rate` to `to_rate` at `quality`, returning
/// `max(1, round(input.len() * to_rate / from_rate))` frames aligned to input
/// time (the resampler's group delay is compensated with a zero head; the tail
/// is flushed with zeros).
pub fn resample_channel_with_quality(
    input: &[f32],
    from_rate: u32,
    to_rate: u32,
    quality: ResampleQuality,
) -> Vec<f32> {
    if from_rate == 0 || to_rate == 0 || input.is_empty() {
        return Vec::new();
    }
    if from_rate == to_rate {
        return input.to_vec();
    }
    let plan = FixedRatePlan::new(quality, f64::from(from_rate), f64::from(to_rate));
    convert(input, from_rate, to_rate, &plan)
}

fn convert(input: &[f32], from_rate: u32, to_rate: u32, plan: &FixedRatePlan) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    let expected = ((input.len() as u128 * to_rate as u128 + from_rate as u128 / 2)
        / from_rate as u128)
        .max(1) as usize;
    let mut resampler = plan.channel(4096);

    let mut out = vec![0.0f32; expected];
    let zeros = [0.0f32; 4096];
    let mut offset = 0usize;
    let mut produced = 0usize;
    while produced < expected {
        let block: &[f32] = if offset < input.len() {
            &input[offset..(offset + 4096).min(input.len())]
        } else {
            &zeros[..]
        };
        let result = resampler.process(block, &mut out[produced..]);
        if offset < input.len() {
            offset += result.consumed;
        }
        produced += result.produced;
        debug_assert!(result.consumed != 0 || result.produced != 0);
    }
    out
}

/// Resample every plane of a non-interleaved buffer with the default kernel.
pub fn resample_planes(channels: &[Vec<f32>], from_rate: u32, to_rate: u32) -> Vec<Vec<f32>> {
    resample_planes_with_quality(channels, from_rate, to_rate, ResampleQuality::Sinc256)
}

/// Resample every plane of a non-interleaved buffer at `quality`.
pub fn resample_planes_with_quality(
    channels: &[Vec<f32>],
    from_rate: u32,
    to_rate: u32,
    quality: ResampleQuality,
) -> Vec<Vec<f32>> {
    if from_rate == 0 || to_rate == 0 {
        return vec![Vec::new(); channels.len()];
    }
    if from_rate == to_rate {
        return channels.to_vec();
    }
    let plan = FixedRatePlan::new(quality, f64::from(from_rate), f64::from(to_rate));
    channels
        .iter()
        .map(|plane| convert(plane, from_rate, to_rate, &plan))
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/resample.rs"]
mod tests;
