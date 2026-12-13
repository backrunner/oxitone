//! GPU centered 2048-pt STFT / overlap-add iSTFT, Kaiser polyphase resampler, and Complex Wiener apportionment.

use metal::{Buffer, ComputeCommandEncoderRef, MTLSize};

use super::context::{dispatch_1d, read_buffer_vec, set_params, MetalContext, StemResult};

#[repr(C)]
#[derive(Clone, Copy)]
struct StftParams {
    channels: u32,
    in_samples: u32,
    num_frames: u32,
    hop_size: u32,
    zero_dc: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ResampleParams {
    channels: u32,
    in_len: u32,
    out_len: u32,
    up: u32,
    down: u32,
    taps: u32,
    half_taps: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WienerParams {
    bins: u32,
    k_stems: u32,
}

pub fn stft_frame_count(samples: usize, hop_length: usize) -> usize {
    1 + samples / hop_length
}

pub fn encode_stft_2048(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    audio_buf: &Buffer,
    spec_out: &Buffer,
    channels: usize,
    samples: usize,
    hop_length: usize,
) -> StemResult<usize> {
    let num_frames = stft_frame_count(samples, hop_length);
    let params = StftParams {
        channels: channels as u32,
        in_samples: samples as u32,
        num_frames: num_frames as u32,
        hop_size: hop_length as u32,
        zero_dc: 0,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_stft_2048")?);
    enc.set_buffer(0, Some(audio_buf), 0);
    enc.set_buffer(1, Some(ctx.hann_2048()), 0);
    enc.set_buffer(2, Some(spec_out), 0);
    set_params(enc, 3, &params);
    enc.dispatch_thread_groups(
        MTLSize::new(1, num_frames as u64, channels as u64),
        MTLSize::new(256, 1, 1),
    );
    Ok(num_frames)
}

#[allow(clippy::too_many_arguments)]
pub fn encode_istft_2048(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    spec_in: &Buffer,
    irfft_scratch: &Buffer,
    audio_out: &Buffer,
    channels: usize,
    num_frames: usize,
    out_samples: usize,
    hop_length: usize,
    zero_dc: bool,
) -> StemResult<()> {
    let params = StftParams {
        channels: channels as u32,
        in_samples: out_samples as u32,
        num_frames: num_frames as u32,
        hop_size: hop_length as u32,
        zero_dc: u32::from(zero_dc),
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_irfft_2048")?);
    enc.set_buffer(0, Some(spec_in), 0);
    enc.set_buffer(1, Some(irfft_scratch), 0);
    set_params(enc, 2, &params);
    enc.dispatch_thread_groups(
        MTLSize::new(1, num_frames as u64, channels as u64),
        MTLSize::new(256, 1, 1),
    );

    enc.set_compute_pipeline_state(ctx.pipeline("oxi_istft_overlap_add_2048")?);
    enc.set_buffer(0, Some(irfft_scratch), 0);
    enc.set_buffer(1, Some(ctx.hann_2048()), 0);
    enc.set_buffer(2, Some(audio_out), 0);
    set_params(enc, 3, &params);
    dispatch_1d(enc, channels * out_samples);
    Ok(())
}

/// Centered 2048-pt Hann STFT: `audio` `[channels, samples]` -> `[channels, 1025, frames, 2]` float32.
pub fn gpu_stft_2048(
    ctx: &MetalContext,
    audio: &[f32],
    channels: usize,
    samples: usize,
    hop_length: usize,
) -> StemResult<(Vec<f32>, usize)> {
    assert_eq!(audio.len(), channels * samples);
    let num_frames = stft_frame_count(samples, hop_length);
    let out_floats = channels * 1025 * num_frames * 2;
    objc::rc::autoreleasepool(|| {
        let in_buf = ctx.alloc_f32(audio);
        let out_buf = ctx.alloc_empty(out_floats * 4);
        let cmd = ctx.queue().new_command_buffer();
        let enc = cmd.new_compute_command_encoder();
        encode_stft_2048(ctx, enc, &in_buf, &out_buf, channels, samples, hop_length)?;
        enc.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();
        Ok((read_buffer_vec::<f32>(&out_buf, out_floats), num_frames))
    })
}

/// Centered 2048-pt Hann iSTFT: `spec_ri` `[channels, 1025, frames, 2]` -> `[channels, length]` float32.
pub fn gpu_istft_2048(
    ctx: &MetalContext,
    spec_ri: &[f32],
    channels: usize,
    num_frames: usize,
    length: usize,
    hop_length: usize,
    zero_dc: bool,
) -> StemResult<Vec<f32>> {
    assert_eq!(spec_ri.len(), channels * 1025 * num_frames * 2);
    objc::rc::autoreleasepool(|| {
        let spec_buf = ctx.alloc_f32(spec_ri);
        let scratch_buf = ctx.alloc_empty(channels * num_frames * 2048 * 4);
        let out_buf = ctx.alloc_empty(channels * length * 4);
        let cmd = ctx.queue().new_command_buffer();
        let enc = cmd.new_compute_command_encoder();
        encode_istft_2048(
            ctx,
            enc,
            &spec_buf,
            &scratch_buf,
            &out_buf,
            channels,
            num_frames,
            length,
            hop_length,
            zero_dc,
        )?;
        enc.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();
        Ok(read_buffer_vec::<f32>(&out_buf, channels * length))
    })
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    let half_x_sq = 0.25 * x * x;
    for k in 1..=32 {
        term *= half_x_sq / ((k as f64) * (k as f64));
        sum += term;
        if term < sum * 1e-15 {
            break;
        }
    }
    sum
}

pub fn build_polyphase_kaiser_table(
    up: usize,
    down: usize,
    taps_per_phase: usize,
    beta: f64,
) -> (Vec<f32>, i32) {
    let half = ((up * taps_per_phase) / 2) as isize;
    let total_taps = (2 * half + 1) as usize;
    let cutoff = 0.47 / (up.max(down) as f64);
    let denom_i0 = bessel_i0(beta);

    let mut filt = vec![0.0_f32; total_taps];
    for (idx, slot) in filt.iter_mut().enumerate() {
        let n = (idx as isize - half) as f64;
        let arg = 2.0 * cutoff * n;
        let sinc = if arg.abs() < 1e-12 {
            1.0
        } else {
            (std::f64::consts::PI * arg).sin() / (std::f64::consts::PI * arg)
        };
        let ratio = (2.0 * (idx as f64) / ((total_taps - 1).max(1) as f64)) - 1.0;
        let win = bessel_i0(beta * (1.0 - ratio * ratio).max(0.0).sqrt()) / denom_i0;
        *slot = (sinc * (2.0 * cutoff * (up as f64)) * win) as f32;
    }

    let mut table = vec![0.0_f32; up * taps_per_phase];
    for phase in 0..up {
        let mut phase_sum = 0.0_f64;
        for k in 0..taps_per_phase {
            let tap_idx = k * up + phase;
            if tap_idx < total_taps {
                let v = filt[tap_idx];
                table[phase * taps_per_phase + k] = v;
                phase_sum += v as f64;
            }
        }
        if phase_sum > 1e-8 {
            let inv = (1.0 / phase_sum) as f32;
            for k in 0..taps_per_phase {
                table[phase * taps_per_phase + k] *= inv;
            }
        }
    }
    (table, half as i32)
}

/// Zero-phase GPU Kaiser polyphase rational resampler on `[channels, in_len]`.
pub fn gpu_resample_rational(
    ctx: &MetalContext,
    audio: &[f32],
    channels: usize,
    in_len: usize,
    up: usize,
    down: usize,
    target_length: Option<usize>,
) -> StemResult<Vec<f32>> {
    assert_eq!(audio.len(), channels * in_len);
    let out_len = target_length
        .unwrap_or_else(|| ((in_len as f64) * (up as f64) / (down as f64)).round() as usize);
    if up == down && out_len == in_len {
        return Ok(audio.to_vec());
    }
    let taps_per_phase = 32usize;
    let (table, half_taps) = build_polyphase_kaiser_table(up, down, taps_per_phase, 10.5);
    let params = ResampleParams {
        channels: channels as u32,
        in_len: in_len as u32,
        out_len: out_len as u32,
        up: up as u32,
        down: down as u32,
        taps: taps_per_phase as u32,
        half_taps,
    };

    objc::rc::autoreleasepool(|| {
        let x_buf = ctx.alloc_f32(audio);
        let t_buf = ctx.alloc_f32(&table);
        let y_buf = ctx.alloc_empty(channels * out_len * 4);
        let cmd = ctx.queue().new_command_buffer();
        let enc = cmd.new_compute_command_encoder();
        enc.set_compute_pipeline_state(ctx.pipeline("oxi_polyphase_resample_1d")?);
        enc.set_buffer(0, Some(&x_buf), 0);
        enc.set_buffer(1, Some(&t_buf), 0);
        enc.set_buffer(2, Some(&y_buf), 0);
        set_params(enc, 3, &params);
        dispatch_1d(enc, channels * out_len);
        enc.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();
        Ok(read_buffer_vec::<f32>(&y_buf, channels * out_len))
    })
}

/// Apportion complex STFT `target_bus` `[bins * 2]` across `k_stems` `raw_estimates` `[k_stems * bins * 2]`.
pub fn complex_wiener_apportion(
    ctx: &MetalContext,
    target_bus: &[f32],
    raw_estimates: &[f32],
    k_stems: usize,
) -> StemResult<(Vec<f32>, Vec<f32>)> {
    assert_eq!(target_bus.len() % 2, 0);
    let bins = target_bus.len() / 2;
    assert_eq!(raw_estimates.len(), k_stems * bins * 2);
    let params = WienerParams {
        bins: bins as u32,
        k_stems: k_stems as u32,
    };

    objc::rc::autoreleasepool(|| {
        let bus_buf = ctx.alloc_f32(target_bus);
        let est_buf = ctx.alloc_f32(raw_estimates);
        let app_buf = ctx.alloc_empty(k_stems * bins * 8);
        let res_buf = ctx.alloc_empty(bins * 8);
        let cmd = ctx.queue().new_command_buffer();
        let enc = cmd.new_compute_command_encoder();
        enc.set_compute_pipeline_state(ctx.pipeline("oxi_complex_wiener_apportion")?);
        enc.set_buffer(0, Some(&bus_buf), 0);
        enc.set_buffer(1, Some(&est_buf), 0);
        enc.set_buffer(2, Some(&app_buf), 0);
        enc.set_buffer(3, Some(&res_buf), 0);
        set_params(enc, 4, &params);
        dispatch_1d(enc, bins);
        enc.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();
        Ok((
            read_buffer_vec::<f32>(&app_buf, k_stems * bins * 2),
            read_buffer_vec::<f32>(&res_buf, bins * 2),
        ))
    })
}

#[cfg(test)]
#[path = "../../tests/unit/dsp_ops.rs"]
mod tests;
