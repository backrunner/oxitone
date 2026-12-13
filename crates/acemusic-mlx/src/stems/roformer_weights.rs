//! GPU weight loading, matrix pre-transposition, and width-grouped MaskEstimator packing for BS-RoFormer.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use half::f16;
use metal::Buffer;

use crate::metal::roformer_ops::CsrBandSplitBuffers;
use crate::metal::{MetalContext, StemError, StemResult};
use crate::weights::SafetensorsFile;

pub struct AxialLayerBuffers {
    pub ff_dim: usize,
    pub attn_gamma: Buffer,
    pub qkv_w: Buffer,
    pub gates_w: Buffer,
    pub gates_b: Buffer,
    pub out_w: Buffer,
    pub rope_freqs: Buffer,
    pub ff_gamma: Buffer,
    pub ff_w1: Buffer,
    pub ff_b1: Buffer,
    pub ff_w2: Buffer,
    pub ff_b2: Buffer,
}

struct RawBandMaskHead {
    w0_row_major: Vec<f16>,
    b0: Vec<f32>,
    w2_row_major: Vec<f16>,
    b2: Vec<f32>,
}

pub struct PackedMaskGroup {
    pub w_in: usize,
    pub group_count: usize,
    pub hidden_dim: usize,
    pub band_indices: Buffer,
    pub band_dest_offsets: Buffer,
    pub w0_f16: Buffer,
    pub b0_f32: Buffer,
    pub w2_f16: Buffer,
    pub b2_f32: Buffer,
}

pub struct BsRoformerWeights {
    pub dim: usize,
    pub depth: usize,
    pub num_stems: usize,
    pub heads: usize,
    pub dim_head: usize,
    pub num_bands: usize,
    pub num_freqs: usize,
    pub total_in: usize,
    pub hop_length: usize,
    pub max_ff_dim: usize,
    pub max_mask_hidden: usize,
    pub band_split: CsrBandSplitBuffers,
    pub blocks: Vec<(AxialLayerBuffers, AxialLayerBuffers)>,
    pub final_gamma: Buffer,
    dim_inputs: Vec<usize>,
    band_offsets_cpu: Vec<usize>,
    mask_hidden_by_band: Vec<usize>,
    raw_masks: Vec<Vec<RawBandMaskHead>>,
    packed_cache: HashMap<Vec<usize>, Vec<PackedMaskGroup>>,
}

fn transpose_2d_f16(src: &[f16], rows: usize, cols: usize) -> Vec<f16> {
    assert_eq!(src.len(), rows * cols);
    let mut dst = vec![f16::ZERO; cols * rows];
    for r in 0..rows {
        let r_off = r * cols;
        for c in 0..cols {
            dst[c * rows + r] = src[r_off + c];
        }
    }
    dst
}

fn load_axial_layer(
    ctx: &MetalContext,
    st: &SafetensorsFile,
    prefix: &str,
    dim: usize,
    heads: usize,
    dim_head: usize,
) -> StemResult<AxialLayerBuffers> {
    let inner = heads * dim_head;
    let (_, attn_gamma) = st.read_f32_vec(&format!("{prefix}.0.norm.gamma"))?;
    let (_, qkv_raw) = st.read_f16_vec(&format!("{prefix}.0.to_qkv.weight"))?;
    let (_, gates_w_raw) = st.read_f16_vec(&format!("{prefix}.0.to_gates.weight"))?;
    let (_, gates_b) = st.read_f32_vec(&format!("{prefix}.0.to_gates.bias"))?;
    let (_, out_w_raw) = st.read_f16_vec(&format!("{prefix}.0.to_out.0.weight"))?;
    let (_, rope_freqs) = st.read_f32_vec(&format!("{prefix}.0.rotary_embed.freqs"))?;
    let (_, ff_gamma) = st.read_f32_vec(&format!("{prefix}.1.net.0.gamma"))?;
    let (ff1_shape, ff_w1_raw) = st.read_f16_vec(&format!("{prefix}.1.net.1.weight"))?;
    let (_, ff_b1) = st.read_f32_vec(&format!("{prefix}.1.net.1.bias"))?;
    let (_, ff_w2_raw) = st.read_f16_vec(&format!("{prefix}.1.net.4.weight"))?;
    let (_, ff_b2) = st.read_f32_vec(&format!("{prefix}.1.net.4.bias"))?;

    let ff_dim = *ff1_shape
        .first()
        .ok_or_else(|| StemError::Weights(format!("Invalid ff_w1 shape at {prefix}")))?;

    Ok(AxialLayerBuffers {
        ff_dim,
        attn_gamma: ctx.alloc_f32(&attn_gamma),
        qkv_w: ctx.alloc_f16(&transpose_2d_f16(&qkv_raw, 3 * inner, dim)),
        gates_w: ctx.alloc_f16(&transpose_2d_f16(&gates_w_raw, heads, dim)),
        gates_b: ctx.alloc_f32(&gates_b),
        out_w: ctx.alloc_f16(&transpose_2d_f16(&out_w_raw, dim, inner)),
        rope_freqs: ctx.alloc_f32(&rope_freqs),
        ff_gamma: ctx.alloc_f32(&ff_gamma),
        ff_w1: ctx.alloc_f16(&transpose_2d_f16(&ff_w1_raw, ff_dim, dim)),
        ff_b1: ctx.alloc_f32(&ff_b1),
        ff_w2: ctx.alloc_f16(&transpose_2d_f16(&ff_w2_raw, dim, ff_dim)),
        ff_b2: ctx.alloc_f32(&ff_b2),
    })
}

impl BsRoformerWeights {
    pub fn load(
        ctx: &MetalContext,
        weights_path: &Path,
        dim: usize,
        depth: usize,
        num_stems: usize,
        hop_length: usize,
        freqs_per_bands: &[usize],
    ) -> StemResult<Self> {
        let st = SafetensorsFile::open(weights_path)?;
        let heads = 8usize;
        let dim_head = 64usize;
        let num_bands = freqs_per_bands.len();
        let num_freqs: usize = freqs_per_bands.iter().sum();
        let dim_inputs: Vec<usize> = freqs_per_bands.iter().map(|&f| f * 4).collect();
        let total_in: usize = dim_inputs.iter().sum();

        let mut band_offsets_cpu = Vec::with_capacity(num_bands);
        let mut running = 0usize;
        for &w in &dim_inputs {
            band_offsets_cpu.push(running);
            running += w;
        }

        let mut bs_gammas = Vec::with_capacity(num_bands);
        let mut bs_weights = Vec::with_capacity(num_bands);
        let mut bs_biases = Vec::with_capacity(num_bands);
        for i in 0..num_bands {
            bs_gammas.push(
                st.read_f32_vec(&format!("band_split.to_features.{i}.0.gamma"))?
                    .1,
            );
            bs_weights.push(
                st.read_f16_vec(&format!("band_split.to_features.{i}.1.weight"))?
                    .1,
            );
            bs_biases.push(
                st.read_f32_vec(&format!("band_split.to_features.{i}.1.bias"))?
                    .1,
            );
        }
        let band_split =
            CsrBandSplitBuffers::new(ctx, &dim_inputs, dim, &bs_gammas, &bs_weights, &bs_biases);

        let mut blocks = Vec::with_capacity(depth);
        let mut max_ff_dim = dim * 2;
        for d_idx in 0..depth {
            let t_layer = load_axial_layer(
                ctx,
                &st,
                &format!("layers.{d_idx}.0.layers.0"),
                dim,
                heads,
                dim_head,
            )?;
            let f_layer = load_axial_layer(
                ctx,
                &st,
                &format!("layers.{d_idx}.1.layers.0"),
                dim,
                heads,
                dim_head,
            )?;
            max_ff_dim = max_ff_dim.max(t_layer.ff_dim).max(f_layer.ff_dim);
            blocks.push((t_layer, f_layer));
        }

        let (_, final_g) = st.read_f32_vec("final_norm.gamma")?;
        let final_gamma = ctx.alloc_f32(&final_g);

        let mut mask_hidden_by_band = vec![0usize; num_bands];
        let mut max_mask_hidden = dim;
        let mut raw_masks = Vec::with_capacity(num_stems);
        for s in 0..num_stems {
            let mut s_bands = Vec::with_capacity(num_bands);
            for b_idx in 0..num_bands {
                let (w0_shape, w0_row_major) =
                    st.read_f16_vec(&format!("mask_estimators.{s}.to_freqs.{b_idx}.0.0.weight"))?;
                let (_, b0) =
                    st.read_f32_vec(&format!("mask_estimators.{s}.to_freqs.{b_idx}.0.0.bias"))?;
                let (_, w2_row_major) =
                    st.read_f16_vec(&format!("mask_estimators.{s}.to_freqs.{b_idx}.0.2.weight"))?;
                let (_, b2) =
                    st.read_f32_vec(&format!("mask_estimators.{s}.to_freqs.{b_idx}.0.2.bias"))?;
                let h_dim = w0_shape[0];
                mask_hidden_by_band[b_idx] = h_dim;
                max_mask_hidden = max_mask_hidden.max(h_dim);
                s_bands.push(RawBandMaskHead {
                    w0_row_major,
                    b0,
                    w2_row_major,
                    b2,
                });
            }
            raw_masks.push(s_bands);
        }

        Ok(Self {
            dim,
            depth,
            num_stems,
            heads,
            dim_head,
            num_bands,
            num_freqs,
            total_in,
            hop_length,
            max_ff_dim,
            max_mask_hidden,
            band_split,
            blocks,
            final_gamma,
            dim_inputs,
            band_offsets_cpu,
            mask_hidden_by_band,
            raw_masks,
            packed_cache: HashMap::new(),
        })
    }

    pub fn ensure_packed_mask_groups<'a>(
        &'a mut self,
        ctx: &MetalContext,
        active_stems: &[usize],
    ) -> &'a [PackedMaskGroup] {
        let key = active_stems.to_vec();
        if !self.packed_cache.contains_key(&key) {
            let packed = self.build_packed_groups(ctx, active_stems);
            self.packed_cache.insert(key.clone(), packed);
        }
        &self.packed_cache[&key]
    }

    fn build_packed_groups(
        &self,
        ctx: &MetalContext,
        active_stems: &[usize],
    ) -> Vec<PackedMaskGroup> {
        let s_count = active_stems.len();
        let mut by_width: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (b_idx, &w_in) in self.dim_inputs.iter().enumerate() {
            by_width
                .entry((w_in, self.mask_hidden_by_band[b_idx]))
                .or_default()
                .push(b_idx);
        }

        let mut groups = Vec::with_capacity(by_width.len());
        for ((w_in, h_dim), band_indices) in by_width {
            let g_count = band_indices.len();
            let b_idx_i32: Vec<i32> = band_indices.iter().map(|&i| i as i32).collect();
            let b_off_i32: Vec<i32> = band_indices
                .iter()
                .map(|&i| self.band_offsets_cpu[i] as i32)
                .collect();

            let mut w0_packed = vec![f16::ZERO; g_count * self.dim * (s_count * h_dim)];
            let mut b0_packed = Vec::with_capacity(g_count * s_count * h_dim);
            let mut w2_packed = vec![f16::ZERO; (g_count * s_count) * h_dim * (w_in * 2)];
            let mut b2_packed = Vec::with_capacity(g_count * s_count * w_in * 2);

            for (g, &b_idx) in band_indices.iter().enumerate() {
                let w0_g_base = g * self.dim * (s_count * h_dim);
                for (local_s, &orig_s) in active_stems.iter().enumerate() {
                    let head = &self.raw_masks[orig_s][b_idx];
                    b0_packed.extend_from_slice(&head.b0);
                    for h in 0..h_dim {
                        let out_col = local_s * h_dim + h;
                        for k in 0..self.dim {
                            w0_packed[w0_g_base + k * (s_count * h_dim) + out_col] =
                                head.w0_row_major[h * self.dim + k];
                        }
                    }

                    let gs = g * s_count + local_s;
                    let w2_gs_base = gs * h_dim * (w_in * 2);
                    b2_packed.extend_from_slice(&head.b2);
                    for col in 0..(w_in * 2) {
                        for h in 0..h_dim {
                            w2_packed[w2_gs_base + h * (w_in * 2) + col] =
                                head.w2_row_major[col * h_dim + h];
                        }
                    }
                }
            }

            groups.push(PackedMaskGroup {
                w_in,
                group_count: g_count,
                hidden_dim: h_dim,
                band_indices: ctx.alloc_i32(&b_idx_i32),
                band_dest_offsets: ctx.alloc_i32(&b_off_i32),
                w0_f16: ctx.alloc_f16(&w0_packed),
                b0_f32: ctx.alloc_f32(&b0_packed),
                w2_f16: ctx.alloc_f16(&w2_packed),
                b2_f32: ctx.alloc_f32(&b2_packed),
            });
        }
        groups
    }
}
