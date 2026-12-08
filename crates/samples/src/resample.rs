//! Offline sample-rate conversion built on the dsp windowed-sinc polyphase
//! resampler (quality target ≥ 100 dB SNR, `03-audio-runtime-spec.md`
//! §数值精度). Control thread only.

use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::resample::SincResampler;

/// Resample one channel from `from_rate` to `to_rate` using the default
/// 64-tap kernel, returning `round(input.len() * to_rate / from_rate)` frames.
pub fn resample_channel(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    resample_channel_with_quality(input, from_rate, to_rate, ResampleQuality::Sinc256)
}

/// Resample one channel from `from_rate` to `to_rate` at `quality`, returning
/// exactly `round(input.len() * to_rate / from_rate)` frames aligned to input
/// time (the resampler's group delay is compensated with a zero head; the tail
/// is flushed with zeros).
pub fn resample_channel_with_quality(
    input: &[f32],
    from_rate: u32,
    to_rate: u32,
    quality: ResampleQuality,
) -> Vec<f32> {
    if from_rate == to_rate || input.is_empty() {
        return input.to_vec();
    }
    let step = from_rate as f64 / to_rate as f64;
    let expected =
        ((input.len() as u64 * to_rate as u64 + from_rate as u64 / 2) / from_rate as u64) as usize;
    let mut resampler = SincResampler::with_quality(quality, step.max(1.0), 4096);
    let head = resampler.latency_input_frames(step).round() as usize;
    let mut feed = vec![0.0f32; head];
    feed.extend_from_slice(input);

    let mut out = vec![0.0f32; expected];
    let zeros = [0.0f32; 4096];
    let mut offset = 0usize;
    let mut produced = 0usize;
    let mut iterations = 0usize;
    let max_iterations = (head + input.len() + expected) / 1024 + 64;
    while produced < expected && iterations < max_iterations {
        iterations += 1;
        let block: &[f32] = if offset < feed.len() {
            &feed[offset..(offset + 4096).min(feed.len())]
        } else {
            &zeros[..]
        };
        let result = resampler.process(block, &mut out[produced..], step);
        if offset < feed.len() {
            offset += result.consumed;
        }
        produced += result.produced;
        if result.consumed == 0 && result.produced == 0 {
            break;
        }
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
    channels
        .iter()
        .map(|plane| resample_channel_with_quality(plane, from_rate, to_rate, quality))
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/resample.rs"]
mod tests;
