//! Metal compute encoders for 62-band CSR BandSplit, RMSNorm, Tiled Batched GEMM, and FlashAttention-2.

use half::f16;
use metal::{Buffer, ComputeCommandEncoderRef, MTLSize};

use super::context::{dispatch_1d, set_params, MetalContext, StemResult};

#[repr(C)]
#[derive(Clone, Copy)]
struct PackSpecParams {
    channels: u32,
    freqs: u32,
    frames: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CsrBandParams {
    num_bands: u32,
    bt: u32,
    total_in: u32,
    dim: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RmsNormParams {
    rows: u32,
    dim: u32,
    eps: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Transpose3dParams {
    d0: u32,
    d1: u32,
    d2: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub enum GemmEpilogue {
    F16None = 0,
    F16SigmoidBias = 1,
    F16BiasGelu = 2,
    F16BiasTanh = 3,
    F32ResidualAdd = 4,
    F32Bias = 5,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GemmParams {
    batch: u32,
    m: u32,
    n: u32,
    k: u32,
    epilogue: u32,
    has_bias: u32,
    bias_per_batch: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FlashAttnParams {
    batch: u32,
    seq_len: u32,
    heads: u32,
}

pub struct CsrBandSplitBuffers {
    pub num_bands: usize,
    pub total_in: usize,
    pub dim: usize,
    pub band_offsets: Buffer,
    pub weight_offsets: Buffer,
    pub gammas: Buffer,
    pub weights_col: Buffer,
    pub biases: Buffer,
}

impl CsrBandSplitBuffers {
    /// Pack irregular band RMSNorm gammas, `[dim, b_len]` FP16 weights (transposed to `[b_len, dim]`), and biases.
    pub fn new(
        ctx: &MetalContext,
        dim_inputs: &[usize],
        dim: usize,
        gammas: &[Vec<f32>],
        weights_row_major: &[Vec<f16>],
        biases: &[Vec<f32>],
    ) -> Self {
        let num_bands = dim_inputs.len();
        let mut b_offs = Vec::with_capacity(num_bands + 1);
        let mut w_offs = Vec::with_capacity(num_bands + 1);
        b_offs.push(0_i32);
        w_offs.push(0_i32);

        let total_in: usize = dim_inputs.iter().sum();
        let mut flat_gammas = Vec::with_capacity(total_in);
        let mut flat_weights_col = Vec::with_capacity(total_in * dim);
        let mut flat_biases = Vec::with_capacity(num_bands * dim);

        for (b_idx, &b_len) in dim_inputs.iter().enumerate() {
            b_offs.push(b_offs[b_idx] + (b_len as i32));
            w_offs.push(w_offs[b_idx] + ((b_len * dim) as i32));
            flat_gammas.extend_from_slice(&gammas[b_idx]);
            flat_biases.extend_from_slice(&biases[b_idx]);

            let w_src = &weights_row_major[b_idx];
            assert_eq!(w_src.len(), dim * b_len);
            for k in 0..b_len {
                for d in 0..dim {
                    flat_weights_col.push(w_src[d * b_len + k]);
                }
            }
        }

        Self {
            num_bands,
            total_in,
            dim,
            band_offsets: ctx.alloc_i32(&b_offs),
            weight_offsets: ctx.alloc_i32(&w_offs),
            gammas: ctx.alloc_f32(&flat_gammas),
            weights_col: ctx.alloc_f16(&flat_weights_col),
            biases: ctx.alloc_f32(&flat_biases),
        }
    }

    pub fn encode(
        &self,
        ctx: &MetalContext,
        enc: &ComputeCommandEncoderRef,
        x_in: &Buffer,
        x_norm_scratch: &Buffer,
        out_f32: &Buffer,
        bt: usize,
    ) -> StemResult<()> {
        let params = CsrBandParams {
            num_bands: self.num_bands as u32,
            bt: bt as u32,
            total_in: self.total_in as u32,
            dim: self.dim as u32,
        };
        enc.set_compute_pipeline_state(ctx.pipeline("oxi_csr_band_rmsnorm_fp16")?);
        enc.set_buffer(0, Some(x_in), 0);
        enc.set_buffer(1, Some(&self.band_offsets), 0);
        enc.set_buffer(2, Some(&self.gammas), 0);
        enc.set_buffer(3, Some(x_norm_scratch), 0);
        set_params(enc, 4, &params);
        enc.dispatch_thread_groups(
            MTLSize::new(1, self.num_bands as u64, bt.div_ceil(4) as u64),
            MTLSize::new(128, 1, 1),
        );

        enc.set_compute_pipeline_state(ctx.pipeline("oxi_csr_band_mma_gemm")?);
        enc.set_buffer(0, Some(x_norm_scratch), 0);
        enc.set_buffer(1, Some(&self.band_offsets), 0);
        enc.set_buffer(2, Some(&self.weight_offsets), 0);
        enc.set_buffer(3, Some(&self.weights_col), 0);
        enc.set_buffer(4, Some(&self.biases), 0);
        enc.set_buffer(5, Some(out_f32), 0);
        set_params(enc, 6, &params);
        enc.dispatch_thread_groups(
            MTLSize::new(
                1,
                self.dim.div_ceil(64) as u64,
                (self.num_bands * bt.div_ceil(32)) as u64,
            ),
            MTLSize::new(128, 1, 1),
        );
        Ok(())
    }
}

pub fn encode_pack_stft_features(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    mix_spec: &Buffer,
    feat_out: &Buffer,
    channels: usize,
    freqs: usize,
    frames: usize,
) -> StemResult<()> {
    let params = PackSpecParams {
        channels: channels as u32,
        freqs: freqs as u32,
        frames: frames as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_pack_stft_features")?);
    enc.set_buffer(0, Some(mix_spec), 0);
    enc.set_buffer(1, Some(feat_out), 0);
    set_params(enc, 2, &params);
    dispatch_1d(enc, frames * freqs * channels);
    Ok(())
}

pub fn encode_rmsnorm(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    x_f32: &Buffer,
    gamma_f32: &Buffer,
    y_out: &Buffer,
    rows: usize,
    dim: usize,
    to_f16: bool,
) -> StemResult<()> {
    let params = RmsNormParams {
        rows: rows as u32,
        dim: dim as u32,
        eps: 1e-12,
    };
    let kernel = if to_f16 {
        "oxi_rmsnorm_f32_to_f16"
    } else {
        "oxi_rmsnorm_f32"
    };
    enc.set_compute_pipeline_state(ctx.pipeline(kernel)?);
    enc.set_buffer(0, Some(x_f32), 0);
    enc.set_buffer(1, Some(gamma_f32), 0);
    enc.set_buffer(2, Some(y_out), 0);
    set_params(enc, 3, &params);
    enc.dispatch_thread_groups(
        MTLSize::new(1, rows.div_ceil(4) as u64, 1),
        MTLSize::new(128, 1, 1),
    );
    Ok(())
}

pub fn encode_transpose_3d_f32(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    src: &Buffer,
    dst: &Buffer,
    d0: usize,
    d1: usize,
    d2: usize,
) -> StemResult<()> {
    let params = Transpose3dParams {
        d0: d0 as u32,
        d1: d1 as u32,
        d2: d2 as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_transpose_3d_f32")?);
    enc.set_buffer(0, Some(src), 0);
    enc.set_buffer(1, Some(dst), 0);
    set_params(enc, 2, &params);
    dispatch_1d(enc, d0 * d1 * d2);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn encode_batched_gemm(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    a_f16: &Buffer,
    b_f16: &Buffer,
    bias_f32: Option<(&Buffer, bool)>,
    residual_f32: Option<&Buffer>,
    out_buf: &Buffer,
    batch: usize,
    m: usize,
    n: usize,
    k: usize,
    epilogue: GemmEpilogue,
) -> StemResult<()> {
    let dummy = ctx.hann_2048();
    let (bias_buf, has_bias, bias_per_batch) = match bias_f32 {
        Some((buf, per_batch)) => (buf, 1u32, u32::from(per_batch)),
        None => (dummy, 0u32, 0u32),
    };
    let res_buf = residual_f32.unwrap_or(dummy);
    let params = GemmParams {
        batch: batch as u32,
        m: m as u32,
        n: n as u32,
        k: k as u32,
        epilogue: epilogue as u32,
        has_bias,
        bias_per_batch,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_batched_gemm_f16")?);
    enc.set_buffer(0, Some(a_f16), 0);
    enc.set_buffer(1, Some(b_f16), 0);
    enc.set_buffer(2, Some(bias_buf), 0);
    enc.set_buffer(3, Some(res_buf), 0);
    enc.set_buffer(4, Some(out_buf), 0);
    enc.set_buffer(5, Some(out_buf), 0);
    set_params(enc, 6, &params);
    enc.dispatch_thread_groups(
        MTLSize::new(1, n.div_ceil(64) as u64, (batch * m.div_ceil(32)) as u64),
        MTLSize::new(128, 1, 1),
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn encode_flash_rope_gated_attn_d64(
    ctx: &MetalContext,
    enc: &ComputeCommandEncoderRef,
    qkv_f16: &Buffer,
    gates_f16: &Buffer,
    rope_freqs_f32: &Buffer,
    merged_out_f16: &Buffer,
    batch: usize,
    seq_len: usize,
    heads: usize,
) -> StemResult<()> {
    let params = FlashAttnParams {
        batch: batch as u32,
        seq_len: seq_len as u32,
        heads: heads as u32,
    };
    enc.set_compute_pipeline_state(ctx.pipeline("oxi_flash_rope_gated_attn_d64")?);
    enc.set_buffer(0, Some(qkv_f16), 0);
    enc.set_buffer(1, Some(gates_f16), 0);
    enc.set_buffer(2, Some(rope_freqs_f32), 0);
    enc.set_buffer(3, Some(merged_out_f16), 0);
    set_params(enc, 4, &params);
    enc.dispatch_thread_groups(
        MTLSize::new(1, seq_len.div_ceil(32) as u64, (batch * heads) as u64),
        MTLSize::new(128, 1, 1),
    );
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/roformer_ops.rs"]
mod tests;
