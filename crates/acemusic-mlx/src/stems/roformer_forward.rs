//! Single-command-buffer GPU forward pass for BS-RoFormer (STFT -> Axial Backbone -> MaskEstimator -> iSTFT).

use std::path::Path;

use metal::{Buffer, ComputeCommandEncoderRef};

use super::roformer_weights::{AxialLayerBuffers, BsRoformerWeights};
use super::taxonomy::DEFAULT_BANDS;
use crate::metal::context::read_buffer_vec;
use crate::metal::dsp_ops::{encode_istft_2048, encode_stft_2048, stft_frame_count};
use crate::metal::mask_ops::{
    encode_apply_complex_masks, encode_fold_stem_groups, encode_mask_group_ops,
};
use crate::metal::roformer_ops::{
    encode_batched_gemm, encode_flash_rope_gated_attn_d64, encode_pack_stft_features,
    encode_rmsnorm, encode_transpose_3d_f32, GemmEpilogue,
};
use crate::metal::{MetalContext, StemResult};

#[derive(Default)]
struct RoformerWorkspace {
    audio_in: Option<Buffer>,
    mix_spec: Option<Buffer>,
    feat_in: Option<Buffer>,
    csr_norm: Option<Buffer>,
    x_a: Option<Buffer>,
    x_b: Option<Buffer>,
    norm_f16: Option<Buffer>,
    qkv: Option<Buffer>,
    gates: Option<Buffer>,
    attn_merged: Option<Buffer>,
    ff_hidden: Option<Buffer>,
    xg_scratch: Option<Buffer>,
    h_raw_scratch: Option<Buffer>,
    h_trans_scratch: Option<Buffer>,
    pre_glu_scratch: Option<Buffer>,
    masks_f32: Option<Buffer>,
    stem_specs: Option<Buffer>,
    folded_specs: Option<Buffer>,
    irfft_scratch: Option<Buffer>,
    wavs_out: Option<Buffer>,
}

pub struct BsRoformerMetal {
    weights: BsRoformerWeights,
    ws: RoformerWorkspace,
}

impl BsRoformerMetal {
    pub fn load(
        ctx: &MetalContext,
        weights_path: &Path,
        dim: usize,
        depth: usize,
        num_stems: usize,
        hop_length: usize,
    ) -> StemResult<Self> {
        let weights = BsRoformerWeights::load(
            ctx,
            weights_path,
            dim,
            depth,
            num_stems,
            hop_length,
            &DEFAULT_BANDS,
        )?;
        Ok(Self {
            weights,
            ws: RoformerWorkspace::default(),
        })
    }

    pub fn num_stems(&self) -> usize {
        self.weights.num_stems
    }

    /// Run full STFT + BandSplit + Axial Transformer + MaskEstimator + optional group fold + batched iSTFT
    /// on stereo `audio_chunk` `[2, samples]` (`audio_chunk.len() == 2 * samples`), returning `[out_stems, 2, samples]`.
    pub fn separate_chunk(
        &mut self,
        ctx: &MetalContext,
        audio_chunk: &[f32],
        samples: usize,
        active_stems: Option<&[usize]>,
        fold_groups_local: Option<&[Vec<usize>]>,
    ) -> StemResult<(usize, Vec<f32>)> {
        let channels = 2usize;
        assert_eq!(audio_chunk.len(), channels * samples);
        let default_stems: Vec<usize>;
        let stem_sel: &[usize] = match active_stems {
            Some(s) => s,
            None => {
                default_stems = (0..self.weights.num_stems).collect();
                &default_stems
            }
        };
        let s_count = stem_sel.len();
        let out_stems = fold_groups_local.map(|g| g.len()).unwrap_or(s_count);

        let frames = stft_frame_count(samples, self.weights.hop_length);
        let nb = self.weights.num_bands;
        let dim = self.weights.dim;
        let inner = self.weights.heads * self.weights.dim_head;
        let total_in = self.weights.total_in;
        let max_h = self.weights.max_mask_hidden;
        let bins_per_stem = channels * self.weights.num_freqs * frames;

        self.ensure_workspace(
            ctx,
            samples,
            frames,
            s_count,
            out_stems,
            bins_per_stem,
            max_h,
        );

        unsafe {
            std::ptr::copy_nonoverlapping(
                audio_chunk.as_ptr(),
                self.ws.audio_in.as_ref().unwrap().contents() as *mut f32,
                audio_chunk.len(),
            );
        }

        let fold_buffers = fold_groups_local.map(|groups| {
            let mut offs = Vec::with_capacity(groups.len() + 1);
            let mut members = Vec::new();
            offs.push(0_i32);
            for g in groups {
                for &m in g {
                    members.push(m as i32);
                }
                offs.push(members.len() as i32);
            }
            (ctx.alloc_i32(&offs), ctx.alloc_i32(&members), groups.len())
        });

        let total_out_floats = out_stems * channels * samples;
        objc::rc::autoreleasepool(|| {
            let packed_groups_ptr: *const [super::roformer_weights::PackedMaskGroup] = {
                let slice = self.weights.ensure_packed_mask_groups(ctx, stem_sel);
                slice as *const [super::roformer_weights::PackedMaskGroup]
            };
            // SAFETY: `self.weights.packed_cache` is not mutated for the remainder of this call.
            let packed_groups = unsafe { &*packed_groups_ptr };

            let cmd = ctx.queue().new_command_buffer();
            let enc = cmd.new_compute_command_encoder();

            let audio_in = self.ws.audio_in.as_ref().unwrap();
            let mix_spec = self.ws.mix_spec.as_ref().unwrap();
            let feat_in = self.ws.feat_in.as_ref().unwrap();
            let csr_norm = self.ws.csr_norm.as_ref().unwrap();
            let x_a = self.ws.x_a.as_ref().unwrap();
            let x_b = self.ws.x_b.as_ref().unwrap();

            encode_stft_2048(
                ctx,
                enc,
                audio_in,
                mix_spec,
                channels,
                samples,
                self.weights.hop_length,
            )?;
            encode_pack_stft_features(
                ctx,
                enc,
                mix_spec,
                feat_in,
                channels,
                self.weights.num_freqs,
                frames,
            )?;
            self.weights
                .band_split
                .encode(ctx, enc, feat_in, csr_norm, x_a, frames)?;

            for (t_layer, f_layer) in &self.weights.blocks {
                // [frames, nb, dim] -> [nb, frames, dim] for Time Axial Attention
                encode_transpose_3d_f32(ctx, enc, x_a, x_b, frames, nb, dim)?;
                self.encode_axial_sublayer(ctx, enc, t_layer, x_b, nb, frames, dim, inner)?;
                // [nb, frames, dim] -> [frames, nb, dim] for Frequency Axial Attention
                encode_transpose_3d_f32(ctx, enc, x_b, x_a, nb, frames, dim)?;
                self.encode_axial_sublayer(ctx, enc, f_layer, x_a, frames, nb, dim, inner)?;
            }

            encode_rmsnorm(
                ctx,
                enc,
                x_a,
                &self.weights.final_gamma,
                x_b,
                frames * nb,
                dim,
                false,
            )?;

            let xg = self.ws.xg_scratch.as_ref().unwrap();
            let h_raw = self.ws.h_raw_scratch.as_ref().unwrap();
            let h_trans = self.ws.h_trans_scratch.as_ref().unwrap();
            let pre_glu = self.ws.pre_glu_scratch.as_ref().unwrap();
            let masks = self.ws.masks_f32.as_ref().unwrap();

            for grp in packed_groups {
                encode_mask_group_ops(
                    ctx,
                    enc,
                    x_b,
                    &grp.band_indices,
                    &grp.band_dest_offsets,
                    &grp.w0_f16,
                    &grp.b0_f32,
                    &grp.w2_f16,
                    &grp.b2_f32,
                    xg,
                    h_raw,
                    h_trans,
                    pre_glu,
                    masks,
                    frames,
                    nb,
                    grp.group_count,
                    s_count,
                    dim,
                    grp.hidden_dim,
                    grp.w_in,
                    total_in,
                )?;
            }

            let stem_specs = self.ws.stem_specs.as_ref().unwrap();
            encode_apply_complex_masks(
                ctx,
                enc,
                mix_spec,
                masks,
                stem_specs,
                s_count,
                channels,
                self.weights.num_freqs,
                frames,
            )?;

            let specs_for_istft = if let Some((ref offs, ref members, n_groups)) = fold_buffers {
                let folded = self.ws.folded_specs.as_ref().unwrap();
                encode_fold_stem_groups(
                    ctx,
                    enc,
                    stem_specs,
                    offs,
                    members,
                    folded,
                    n_groups,
                    bins_per_stem,
                )?;
                folded
            } else {
                stem_specs
            };

            encode_istft_2048(
                ctx,
                enc,
                specs_for_istft,
                self.ws.irfft_scratch.as_ref().unwrap(),
                self.ws.wavs_out.as_ref().unwrap(),
                out_stems * channels,
                frames,
                samples,
                self.weights.hop_length,
                true,
            )?;

            enc.end_encoding();
            cmd.commit();
            cmd.wait_until_completed();

            Ok((
                out_stems,
                read_buffer_vec::<f32>(self.ws.wavs_out.as_ref().unwrap(), total_out_floats),
            ))
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_axial_sublayer(
        &self,
        ctx: &MetalContext,
        enc: &ComputeCommandEncoderRef,
        layer: &AxialLayerBuffers,
        x_f32: &Buffer,
        batch: usize,
        seq_len: usize,
        dim: usize,
        inner: usize,
    ) -> StemResult<()> {
        let rows = batch * seq_len;
        let norm_f16 = self.ws.norm_f16.as_ref().unwrap();
        let qkv = self.ws.qkv.as_ref().unwrap();
        let gates = self.ws.gates.as_ref().unwrap();
        let merged = self.ws.attn_merged.as_ref().unwrap();
        let ff_hidden = self.ws.ff_hidden.as_ref().unwrap();

        encode_rmsnorm(
            ctx,
            enc,
            x_f32,
            &layer.attn_gamma,
            norm_f16,
            rows,
            dim,
            true,
        )?;
        encode_batched_gemm(
            ctx,
            enc,
            norm_f16,
            &layer.qkv_w,
            None,
            None,
            qkv,
            1,
            rows,
            3 * inner,
            dim,
            GemmEpilogue::F16None,
        )?;
        encode_batched_gemm(
            ctx,
            enc,
            norm_f16,
            &layer.gates_w,
            Some((&layer.gates_b, false)),
            None,
            gates,
            1,
            rows,
            self.weights.heads,
            dim,
            GemmEpilogue::F16SigmoidBias,
        )?;
        encode_flash_rope_gated_attn_d64(
            ctx,
            enc,
            qkv,
            gates,
            &layer.rope_freqs,
            merged,
            batch,
            seq_len,
            self.weights.heads,
        )?;
        encode_batched_gemm(
            ctx,
            enc,
            merged,
            &layer.out_w,
            None,
            Some(x_f32),
            x_f32,
            1,
            rows,
            dim,
            inner,
            GemmEpilogue::F32ResidualAdd,
        )?;

        encode_rmsnorm(ctx, enc, x_f32, &layer.ff_gamma, norm_f16, rows, dim, true)?;
        encode_batched_gemm(
            ctx,
            enc,
            norm_f16,
            &layer.ff_w1,
            Some((&layer.ff_b1, false)),
            None,
            ff_hidden,
            1,
            rows,
            layer.ff_dim,
            dim,
            GemmEpilogue::F16BiasGelu,
        )?;
        encode_batched_gemm(
            ctx,
            enc,
            ff_hidden,
            &layer.ff_w2,
            Some((&layer.ff_b2, false)),
            Some(x_f32),
            x_f32,
            1,
            rows,
            dim,
            layer.ff_dim,
            GemmEpilogue::F32ResidualAdd,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn ensure_workspace(
        &mut self,
        ctx: &MetalContext,
        samples: usize,
        frames: usize,
        s_count: usize,
        out_stems: usize,
        bins_per_stem: usize,
        max_mask_hidden: usize,
    ) {
        let nb = self.weights.num_bands;
        let dim = self.weights.dim;
        let inner = self.weights.heads * self.weights.dim_head;
        let rows = frames * nb;
        let total_in = self.weights.total_in;
        let max_g = 24usize;
        let max_w_in = 516usize;

        ctx.ensure_buffer(&mut self.ws.audio_in, 2 * samples * 4);
        ctx.ensure_buffer(&mut self.ws.mix_spec, bins_per_stem * 8);
        ctx.ensure_buffer(&mut self.ws.feat_in, frames * total_in * 4);
        ctx.ensure_buffer(&mut self.ws.csr_norm, frames * total_in * 2);
        ctx.ensure_buffer(&mut self.ws.x_a, rows * dim * 4);
        ctx.ensure_buffer(&mut self.ws.x_b, rows * dim * 4);
        ctx.ensure_buffer(&mut self.ws.norm_f16, rows * dim * 2);
        ctx.ensure_buffer(&mut self.ws.qkv, rows * 3 * inner * 2);
        ctx.ensure_buffer(&mut self.ws.gates, rows * self.weights.heads * 2);
        ctx.ensure_buffer(&mut self.ws.attn_merged, rows * inner * 2);
        ctx.ensure_buffer(&mut self.ws.ff_hidden, rows * self.weights.max_ff_dim * 2);
        ctx.ensure_buffer(&mut self.ws.xg_scratch, max_g * frames * dim * 2);
        ctx.ensure_buffer(
            &mut self.ws.h_raw_scratch,
            max_g * frames * s_count * max_mask_hidden * 2,
        );
        ctx.ensure_buffer(
            &mut self.ws.h_trans_scratch,
            max_g * s_count * frames * max_mask_hidden * 2,
        );
        ctx.ensure_buffer(
            &mut self.ws.pre_glu_scratch,
            max_g * s_count * frames * (max_w_in * 2) * 4,
        );
        ctx.ensure_buffer(&mut self.ws.masks_f32, s_count * frames * total_in * 4);
        ctx.ensure_buffer(&mut self.ws.stem_specs, s_count * bins_per_stem * 8);
        ctx.ensure_buffer(&mut self.ws.folded_specs, out_stems * bins_per_stem * 8);
        ctx.ensure_buffer(
            &mut self.ws.irfft_scratch,
            out_stems * 2 * frames * 2048 * 4,
        );
        ctx.ensure_buffer(&mut self.ws.wavs_out, out_stems * 2 * samples * 4);
    }
}
