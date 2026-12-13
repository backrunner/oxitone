//! Metal compute encoders for width-grouped BS-RoFormer MaskEstimator GLU heads and STFT mask folding.

use metal::{Buffer, ComputeCommandEncoderRef};

use super::context::{dispatch_1d, set_params, MetalContext, StemResult};
use super::roformer_ops::{encode_batched_gemm, GemmEpilogue};

#[repr(C)]
#[derive(Clone, Copy)]
struct GatherBandsParams {
    frames: u32,
    num_bands: u32,
    group_count: u32,
    dim: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TransposeMaskHiddenParams {
    group_count: u32,
    frames: u32,
    num_stems: u32,
    hidden_dim: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GluScatterParams {
    group_count: u32,
    num_stems: u32,
    frames: u32,
    w_in: u32,
    total_in: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ComplexMaskParams {
    num_stems: u32,
    channels: u32,
    freqs: u32,
    frames: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FoldGroupsParams {
    num_groups: u32,
    bins_per_stem: u32,
}

#[allow(clippy::too_many_arguments)]
pub fn encode_mask_group_ops(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    x_final_f32: &Buffer,
    band_indices_i32: &Buffer,
    band_dest_offsets_i32: &Buffer,
    w0_f16: &Buffer,
    b0_f32: &Buffer,
    w2_f16: &Buffer,
    b2_f32: &Buffer,
    xg_scratch: &Buffer,
    h_raw_scratch: &Buffer,
    h_trans_scratch: &Buffer,
    pre_glu_scratch: &Buffer,
    masks_out_f32: &Buffer,
    frames: usize,
    num_bands: usize,
    group_count: usize,
    num_stems: usize,
    dim: usize,
    hidden_dim: usize,
    w_in: usize,
    total_in: usize,
) -> StemResult<()> {
    let gather_p = GatherBandsParams {
        frames: frames as u32,
        num_bands: num_bands as u32,
        group_count: group_count as u32,
        dim: dim as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_gather_bands_f16")?);
    enc.set_buffer(0, Some(x_final_f32), 0);
    enc.set_buffer(1, Some(band_indices_i32), 0);
    enc.set_buffer(2, Some(xg_scratch), 0);
    set_params(enc, 3, &gather_p);
    dispatch_1d(enc, group_count * frames * dim);

    encode_batched_gemm(
        ctx,
        enc,
        xg_scratch,
        w0_f16,
        Some((b0_f32, true)),
        None,
        h_raw_scratch,
        group_count,
        frames,
        num_stems * hidden_dim,
        dim,
        GemmEpilogue::F16BiasTanh,
    )?;

    let trans_p = TransposeMaskHiddenParams {
        group_count: group_count as u32,
        frames: frames as u32,
        num_stems: num_stems as u32,
        hidden_dim: hidden_dim as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_transpose_mask_hidden")?);
    enc.set_buffer(0, Some(h_raw_scratch), 0);
    enc.set_buffer(1, Some(h_trans_scratch), 0);
    set_params(enc, 2, &trans_p);
    dispatch_1d(enc, group_count * num_stems * frames * hidden_dim);

    encode_batched_gemm(
        ctx,
        enc,
        h_trans_scratch,
        w2_f16,
        Some((b2_f32, true)),
        None,
        pre_glu_scratch,
        group_count * num_stems,
        frames,
        w_in * 2,
        hidden_dim,
        GemmEpilogue::F32Bias,
    )?;

    let glu_p = GluScatterParams {
        group_count: group_count as u32,
        num_stems: num_stems as u32,
        frames: frames as u32,
        w_in: w_in as u32,
        total_in: total_in as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_glu_scatter_masks")?);
    enc.set_buffer(0, Some(pre_glu_scratch), 0);
    enc.set_buffer(1, Some(band_dest_offsets_i32), 0);
    enc.set_buffer(2, Some(masks_out_f32), 0);
    set_params(enc, 3, &glu_p);
    dispatch_1d(enc, group_count * num_stems * frames * w_in);
    Ok(())
}

pub fn encode_apply_complex_masks(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    mix_spec: &Buffer,
    masks_f32: &Buffer,
    stem_specs_out: &Buffer,
    num_stems: usize,
    channels: usize,
    freqs: usize,
    frames: usize,
) -> StemResult<()> {
    let params = ComplexMaskParams {
        num_stems: num_stems as u32,
        channels: channels as u32,
        freqs: freqs as u32,
        frames: frames as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_apply_complex_masks")?);
    enc.set_buffer(0, Some(mix_spec), 0);
    enc.set_buffer(1, Some(masks_f32), 0);
    enc.set_buffer(2, Some(stem_specs_out), 0);
    set_params(enc, 3, &params);
    dispatch_1d(enc, num_stems * channels * freqs * frames);
    Ok(())
}

pub fn encode_fold_stem_groups(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    raw_specs: &Buffer,
    group_offsets_i32: &Buffer,
    group_members_i32: &Buffer,
    folded_specs_out: &Buffer,
    num_groups: usize,
    bins_per_stem: usize,
) -> StemResult<()> {
    let params = FoldGroupsParams {
        num_groups: num_groups as u32,
        bins_per_stem: bins_per_stem as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_fold_stem_groups")?);
    enc.set_buffer(0, Some(raw_specs), 0);
    enc.set_buffer(1, Some(group_offsets_i32), 0);
    enc.set_buffer(2, Some(group_members_i32), 0);
    enc.set_buffer(3, Some(folded_specs_out), 0);
    set_params(enc, 4, &params);
    dispatch_1d(enc, num_groups * bins_per_stem);
    Ok(())
}
