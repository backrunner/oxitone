#include <metal_stdlib>
#include <metal_simdgroup>
#include <metal_simdgroup_matrix>
using namespace metal;

struct PackSpecParams {
    uint channels;
    uint freqs;
    uint frames;
};

struct CsrBandParams {
    uint num_bands;
    uint bt;
    uint total_in;
    uint dim;
};

struct RmsNormParams {
    uint rows;
    uint dim;
    float eps;
};

struct Transpose3dParams {
    uint d0;
    uint d1;
    uint d2;
};

// Epilogue modes for oxi_batched_gemm_f16:
// 0 = half(acc) -> out_f16
// 1 = half(sigmoid(acc + bias)) -> out_f16
// 2 = half(gelu(acc + bias)) -> out_f16
// 3 = half(tanh(acc + bias)) -> out_f16
// 4 = res_f32 + acc + (has_bias ? bias : 0) -> out_f32
// 5 = acc + bias -> out_f32
struct GemmParams {
    uint batch;
    uint m;
    uint n;
    uint k;
    uint epilogue;
    uint has_bias;
    uint bias_per_batch;
};

struct FlashAttnParams {
    uint batch;
    uint seq_len;
    uint heads;
};

struct GatherBandsParams {
    uint frames;
    uint num_bands;
    uint group_count;
    uint dim;
};

struct TransposeMaskHiddenParams {
    uint group_count;
    uint frames;
    uint num_stems;
    uint hidden_dim;
};

struct GluScatterParams {
    uint group_count;
    uint num_stems;
    uint frames;
    uint w_in;
    uint total_in;
};

struct ComplexMaskParams {
    uint num_stems;
    uint channels;
    uint freqs;
    uint frames;
};

struct FoldGroupsParams {
    uint num_groups;
    uint bins_per_stem;
};

inline float exact_gelu(float x) {
    // Abramowitz & Stegun 7.1.26 rational erf approximation (max abs error < 1.5e-7).
    const float z = min(abs(x) * 0.7071067811865475f, 9.0f);
    const float t = 1.0f / fma(0.3275911f, z, 1.0f);
    float poly = 1.061405429f;
    poly = fma(poly, t, -1.453152027f);
    poly = fma(poly, t, 1.421413741f);
    poly = fma(poly, t, -0.284496736f);
    poly = fma(poly, t, 0.254829592f);
    const float erfc_z = poly * t * exp(-z * z);
    const float cdf = (x >= 0.0f) ? (1.0f - 0.5f * erfc_z) : (0.5f * erfc_z);
    return x * cdf;
}

// Transpose mix_spec [channels, freqs, frames] (float2) -> feat_in [frames, freqs * channels * 2] (float).
kernel void oxi_pack_stft_features(
    device const float2* mix_spec [[buffer(0)]],
    device float* feat_out [[buffer(1)]],
    constant PackSpecParams& p [[buffer(2)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint complex_bins_per_frame = p.freqs * p.channels;
    const uint total = p.frames * complex_bins_per_frame;
    if (gid >= total) return;

    const uint frame = gid / complex_bins_per_frame;
    const uint rem = gid % complex_bins_per_frame;
    const uint freq = rem / p.channels;
    const uint ch = rem % p.channels;

    const float2 val = mix_spec[(size_t(ch) * size_t(p.freqs) + size_t(freq)) * size_t(p.frames) + size_t(frame)];
    const size_t dst = size_t(gid) * 2ul;
    feat_out[dst] = val.x;
    feat_out[dst + 1ul] = val.y;
}

// Step 1 of 62-band CSR BandSplit: fused per-band RMSNorm writing contiguous FP16 [bt, total_in].
// Grid: (128, num_bands, ceil(bt / 4)), Threadgroup: (128, 1, 1)
kernel void oxi_csr_band_rmsnorm_fp16(
    device const float* x [[buffer(0)]],
    device const int* band_offsets [[buffer(1)]],
    device const float* gammas [[buffer(2)]],
    device half* x_norm_fp16 [[buffer(3)]],
    constant CsrBandParams& p [[buffer(4)]],
    uint sg_id [[simdgroup_index_in_threadgroup]],
    uint lane [[thread_index_in_simdgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint band = tg_pos.y;
    const uint bt = tg_pos.z * 4u + sg_id;
    if (band >= p.num_bands || bt >= p.bt) return;

    const int b_start = band_offsets[band];
    const int b_len = band_offsets[band + 1u] - b_start;
    const size_t base = size_t(bt) * size_t(p.total_in) + size_t(b_start);

    float sq = 0.0f;
    for (int k = int(lane); k < b_len; k += 32) {
        float v = x[base + size_t(k)];
        sq = fma(v, v, sq);
    }
    const float norm_sq = simd_sum(sq);
    const float scale = sqrt(float(b_len)) * rsqrt(max(norm_sq, 1e-24f));

    for (int k = int(lane); k < b_len; k += 32) {
        float normed = x[base + size_t(k)] * scale * gammas[b_start + k];
        x_norm_fp16[base + size_t(k)] = half(normed);
    }
}

// Step 2 of 62-band CSR BandSplit: simdgroup_half8x8 tiled MMA -> out [bt, num_bands, dim] float32.
// Grid: (128, ceil(dim / 64), num_bands * ceil(bt / 32)), Threadgroup: (128, 1, 1)
kernel void oxi_csr_band_mma_gemm(
    device const half* x_norm_fp16 [[buffer(0)]],
    device const int* band_offsets [[buffer(1)]],
    device const int* weight_offsets [[buffer(2)]],
    device const half* weights_col [[buffer(3)]],
    device const float* biases [[buffer(4)]],
    device float* out [[buffer(5)]],
    constant CsrBandParams& p [[buffer(6)]],
    uint sg_id [[simdgroup_index_in_threadgroup]],
    uint tid [[thread_index_in_threadgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint bt_blocks = (p.bt + 31u) / 32u;
    const uint band = tg_pos.z / bt_blocks;
    const uint base_bt = (tg_pos.z % bt_blocks) * 32u;
    const uint base_d = tg_pos.y * 64u;
    if (band >= p.num_bands || base_bt >= p.bt || base_d >= p.dim) return;

    const uint sg_m = (sg_id >> 1u) * 16u;
    const uint sg_n = (sg_id & 1u) * 32u;

    const int b_start = band_offsets[band];
    const int b_len = band_offsets[band + 1u] - b_start;
    const size_t w_base = size_t(weight_offsets[band]);
    const size_t bias_base = size_t(band) * size_t(p.dim);

    threadgroup half tg_a[32][20];
    threadgroup half tg_b[16][68];
    threadgroup float tg_c[32][68];

    simdgroup_float8x8 acc[2][4];
    for (int m = 0; m < 2; ++m) {
        for (int n = 0; n < 4; ++n) {
            acc[m][n] = make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
        }
    }

    for (int k0 = 0; k0 < b_len; k0 += 16) {
        for (uint idx = tid; idx < 512u; idx += 128u) {
            const uint r = idx >> 4u;
            const uint c = idx & 15u;
            const uint bt = base_bt + r;
            const int k = k0 + int(c);
            tg_a[r][c] = (bt < p.bt && k < b_len)
                ? x_norm_fp16[size_t(bt) * size_t(p.total_in) + size_t(b_start + k)]
                : half(0.0h);
        }
        for (uint idx = tid; idx < 1024u; idx += 128u) {
            const uint r = idx >> 6u;
            const uint c = idx & 63u;
            const int k = k0 + int(r);
            const uint d = base_d + c;
            tg_b[r][c] = (k < b_len && d < p.dim)
                ? weights_col[w_base + size_t(k) * size_t(p.dim) + size_t(d)]
                : half(0.0h);
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);

        simdgroup_half8x8 af[2], bf[4];
        for (uint ks = 0u; ks < 16u; ks += 8u) {
            for (int m = 0; m < 2; ++m) simdgroup_load(af[m], &tg_a[sg_m + uint(m * 8)][ks], 20);
            for (int n = 0; n < 4; ++n) simdgroup_load(bf[n], &tg_b[ks][sg_n + uint(n * 8)], 68);
            for (int m = 0; m < 2; ++m) {
                for (int n = 0; n < 4; ++n) {
                    simdgroup_multiply_accumulate(acc[m][n], af[m], bf[n], acc[m][n]);
                }
            }
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }

    for (int m = 0; m < 2; ++m) {
        for (int n = 0; n < 4; ++n) {
            simdgroup_store(acc[m][n], &tg_c[sg_m + uint(m * 8)][sg_n + uint(n * 8)], 68);
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    for (uint idx = tid; idx < 2048u; idx += 128u) {
        const uint r = idx >> 6u;
        const uint c = idx & 63u;
        const uint bt = base_bt + r;
        const uint d = base_d + c;
        if (bt < p.bt && d < p.dim) {
            const size_t out_at = (size_t(bt) * size_t(p.num_bands) + size_t(band)) * size_t(p.dim) + size_t(d);
            out[out_at] = tg_c[r][c] + biases[bias_base + size_t(d)];
        }
    }
}

// Standard RMSNorm: float32 [rows, dim] -> half [rows, dim].
// Grid: (128, ceil(rows / 4), 1), Threadgroup: (128, 1, 1)
kernel void oxi_rmsnorm_f32_to_f16(
    device const float* x [[buffer(0)]],
    device const float* gamma [[buffer(1)]],
    device half* y [[buffer(2)]],
    constant RmsNormParams& p [[buffer(3)]],
    uint sg_id [[simdgroup_index_in_threadgroup]],
    uint lane [[thread_index_in_simdgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint row = tg_pos.y * 4u + sg_id;
    if (row >= p.rows) return;

    const size_t base = size_t(row) * size_t(p.dim);
    float sq = 0.0f;
    for (uint k = lane; k < p.dim; k += 32u) {
        float v = x[base + size_t(k)];
        sq = fma(v, v, sq);
    }
    const float scale = rsqrt(simd_sum(sq) / float(p.dim) + p.eps);
    for (uint k = lane; k < p.dim; k += 32u) {
        y[base + size_t(k)] = half(x[base + size_t(k)] * scale * gamma[k]);
    }
}

// Standard RMSNorm keeping float32 precision (for final_norm).
kernel void oxi_rmsnorm_f32(
    device const float* x [[buffer(0)]],
    device const float* gamma [[buffer(1)]],
    device float* y [[buffer(2)]],
    constant RmsNormParams& p [[buffer(3)]],
    uint sg_id [[simdgroup_index_in_threadgroup]],
    uint lane [[thread_index_in_simdgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint row = tg_pos.y * 4u + sg_id;
    if (row >= p.rows) return;

    const size_t base = size_t(row) * size_t(p.dim);
    float sq = 0.0f;
    for (uint k = lane; k < p.dim; k += 32u) {
        float v = x[base + size_t(k)];
        sq = fma(v, v, sq);
    }
    const float scale = rsqrt(simd_sum(sq) / float(p.dim) + p.eps);
    for (uint k = lane; k < p.dim; k += 32u) {
        y[base + size_t(k)] = x[base + size_t(k)] * scale * gamma[k];
    }
}

// 3D transpose [d0, d1, d2] -> [d1, d0, d2] in float32 (Time <-> Freq axial view swap).
kernel void oxi_transpose_3d_f32(
    device const float* src [[buffer(0)]],
    device float* dst [[buffer(1)]],
    constant Transpose3dParams& p [[buffer(2)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.d0 * p.d1 * p.d2;
    if (gid >= total) return;

    const uint d = gid % p.d2;
    const uint rem = gid / p.d2;
    const uint i0 = rem % p.d0;
    const uint i1 = rem / p.d0;

    dst[(size_t(i1) * size_t(p.d0) + size_t(i0)) * size_t(p.d2) + size_t(d)] =
        src[(size_t(i0) * size_t(p.d1) + size_t(i1)) * size_t(p.d2) + size_t(d)];
}

// High-occupancy (6.6 KB threadgroup SRAM -> 4x occupancy) simdgroup_half8x8 Batched/2D Tiled GEMM.
// Computes [batch, M, K] (half) x [batch, K, N] (half) with fused bias / activation / FP32 residual epilogues.
// Grid: (128, ceil(N / 64), batch * ceil(M / 32)), Threadgroup: (128, 1, 1)
kernel void oxi_batched_gemm_f16(
    device const half* a [[buffer(0)]],
    device const half* b [[buffer(1)]],
    device const float* bias [[buffer(2)]],
    device const float* residual_in [[buffer(3)]],
    device half* out_f16 [[buffer(4)]],
    device float* out_f32 [[buffer(5)]],
    constant GemmParams& p [[buffer(6)]],
    uint sg_id [[simdgroup_index_in_threadgroup]],
    uint tid [[thread_index_in_threadgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint m_blocks = (p.m + 31u) / 32u;
    const uint batch_idx = tg_pos.z / m_blocks;
    const uint base_m = (tg_pos.z % m_blocks) * 32u;
    const uint base_n = tg_pos.y * 64u;
    if (batch_idx >= p.batch || base_m >= p.m || base_n >= p.n) return;

    const uint sg_m = (sg_id >> 1u) * 16u;
    const uint sg_n = (sg_id & 1u) * 32u;

    const size_t a_batch_base = size_t(batch_idx) * size_t(p.m) * size_t(p.k);
    const size_t b_batch_base = size_t(batch_idx) * size_t(p.k) * size_t(p.n);
    const size_t out_batch_base = size_t(batch_idx) * size_t(p.m) * size_t(p.n);
    const size_t bias_base = (p.bias_per_batch != 0u) ? (size_t(batch_idx) * size_t(p.n)) : 0ul;

    threadgroup half tg_a[32][36];
    threadgroup half tg_b[32][68];
    threadgroup float tg_c[32][68];

    simdgroup_float8x8 acc[2][4];
    for (int m = 0; m < 2; ++m) {
        for (int n = 0; n < 4; ++n) {
            acc[m][n] = make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
        }
    }

    for (uint k0 = 0u; k0 < p.k; k0 += 32u) {
        for (uint idx = tid; idx < 1024u; idx += 128u) {
            const uint r = idx >> 5u;
            const uint c = idx & 31u;
            const uint row = base_m + r;
            const uint col = k0 + c;
            tg_a[r][c] = (row < p.m && col < p.k)
                ? a[a_batch_base + size_t(row) * size_t(p.k) + size_t(col)]
                : half(0.0h);
        }
        for (uint idx = tid; idx < 2048u; idx += 128u) {
            const uint r = idx >> 6u;
            const uint c = idx & 63u;
            const uint row = k0 + r;
            const uint col = base_n + c;
            tg_b[r][c] = (row < p.k && col < p.n)
                ? b[b_batch_base + size_t(row) * size_t(p.n) + size_t(col)]
                : half(0.0h);
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);

        simdgroup_half8x8 af[2], bf[4];
        for (uint ks = 0u; ks < 32u; ks += 8u) {
            for (int m = 0; m < 2; ++m) simdgroup_load(af[m], &tg_a[sg_m + uint(m * 8)][ks], 36);
            for (int n = 0; n < 4; ++n) simdgroup_load(bf[n], &tg_b[ks][sg_n + uint(n * 8)], 68);
            for (int m = 0; m < 2; ++m) {
                for (int n = 0; n < 4; ++n) {
                    simdgroup_multiply_accumulate(acc[m][n], af[m], bf[n], acc[m][n]);
                }
            }
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }

    for (int m = 0; m < 2; ++m) {
        for (int n = 0; n < 4; ++n) {
            simdgroup_store(acc[m][n], &tg_c[sg_m + uint(m * 8)][sg_n + uint(n * 8)], 68);
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    for (uint idx = tid; idx < 2048u; idx += 128u) {
        const uint r = idx >> 6u;
        const uint c = idx & 63u;
        const uint row = base_m + r;
        const uint col = base_n + c;
        if (row >= p.m || col >= p.n) continue;

        float val = tg_c[r][c];
        if (p.has_bias != 0u) {
            val += bias[bias_base + size_t(col)];
        }
        const size_t dst = out_batch_base + size_t(row) * size_t(p.n) + size_t(col);

        if (p.epilogue == 0u) {
            out_f16[dst] = half(val);
        } else if (p.epilogue == 1u) {
            out_f16[dst] = half(1.0f / (1.0f + exp(-val)));
        } else if (p.epilogue == 2u) {
            out_f16[dst] = half(exact_gelu(val));
        } else if (p.epilogue == 3u) {
            out_f16[dst] = half(precise::tanh(val));
        } else if (p.epilogue == 4u) {
            out_f32[dst] = residual_in[dst] + val;
        } else {
            out_f32[dst] = val;
        }
    }
}

// Fused Interleaved-RoPE + FlashAttention-2 (head_dim=64) + Sigmoid Gate Multiply.
// qkv: [batch, seq_len, 3, heads, 64] (half), gates: [batch, seq_len, heads] (half) -> out: [batch, seq_len, heads * 64] (half).
// Grid: (128, ceil(seq_len / 32), batch * heads), Threadgroup: (128, 1, 1)
kernel void oxi_flash_rope_gated_attn_d64(
    device const half* qkv [[buffer(0)]],
    device const half* gates [[buffer(1)]],
    device const float* rope_freqs [[buffer(2)]],
    device half* merged_out [[buffer(3)]],
    constant FlashAttnParams& p [[buffer(4)]],
    uint sg_id [[simdgroup_index_in_threadgroup]],
    uint lane [[thread_index_in_simdgroup]],
    uint tid [[thread_index_in_threadgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint bh = tg_pos.z;
    if (bh >= p.batch * p.heads) return;
    const uint b = bh / p.heads;
    const uint h = bh % p.heads;
    const uint q_block = tg_pos.y * 32u;
    if (q_block >= p.seq_len) return;

    threadgroup half tg_kt[64][36];
    threadgroup half tg_v[32][68];
    threadgroup float tg_s[4][8][36];
    threadgroup half tg_p[4][8][36];
    threadgroup float tg_o[4][8][68];

    // Stage Q (32 rows x 64 dims) inside tg_kt (first 32x68 halfs fit cleanly in tg_v[32][68]) before loading Q into registers!
    for (uint idx = tid; idx < 1024u; idx += 128u) {
        const uint qr = idx >> 5u;
        const uint pair = idx & 31u;
        const uint q_pos = q_block + qr;
        half rq0 = half(0.0h);
        half rq1 = half(0.0h);
        if (q_pos < p.seq_len) {
            const size_t q_base = (((size_t(b) * size_t(p.seq_len) + size_t(q_pos)) * 3ul + 0ul) * size_t(p.heads) + size_t(h)) * 64ul;
            const float q0 = float(qkv[q_base + size_t(pair * 2u)]);
            const float q1 = float(qkv[q_base + size_t(pair * 2u + 1u)]);
            float cs;
            float sn = precise::sincos(float(q_pos) * rope_freqs[pair], cs);
            rq0 = half(fma(q0, cs, -q1 * sn));
            rq1 = half(fma(q0, sn, q1 * cs));
        }
        tg_v[qr][pair * 2u] = rq0;
        tg_v[qr][pair * 2u + 1u] = rq1;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    simdgroup_half8x8 q_reg[8];
    for (uint d = 0u; d < 8u; ++d) {
        simdgroup_load(q_reg[d], &tg_v[sg_id * 8u][d * 8u], 68);
    }

    simdgroup_float8x8 o_acc[8];
    for (uint d = 0u; d < 8u; ++d) {
        o_acc[d] = make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
    }

    const uint row_in_sg = lane >> 2u; // 0..7
    const uint sub = lane & 3u;        // 0..3
    float m_prev = -INFINITY;
    float l_prev = 0.0f;
    threadgroup_barrier(mem_flags::mem_threadgroup);

    for (uint k_block = 0u; k_block < p.seq_len; k_block += 32u) {
        for (uint idx = tid; idx < 1024u; idx += 128u) {
            const uint kc = idx >> 5u;
            const uint pair = idx & 31u;
            const uint k_pos = k_block + kc;
            half rk0 = half(0.0h), rk1 = half(0.0h);
            half v0 = half(0.0h), v1 = half(0.0h);
            if (k_pos < p.seq_len) {
                const size_t base_seq = (size_t(b) * size_t(p.seq_len) + size_t(k_pos)) * 3ul;
                const size_t k_base = ((base_seq + 1ul) * size_t(p.heads) + size_t(h)) * 64ul;
                const size_t v_base = ((base_seq + 2ul) * size_t(p.heads) + size_t(h)) * 64ul;
                const float fk0 = float(qkv[k_base + size_t(pair * 2u)]);
                const float fk1 = float(qkv[k_base + size_t(pair * 2u + 1u)]);
                float cs;
                float sn = precise::sincos(float(k_pos) * rope_freqs[pair], cs);
                rk0 = half(fma(fk0, cs, -fk1 * sn));
                rk1 = half(fma(fk0, sn, fk1 * cs));
                v0 = qkv[v_base + size_t(pair * 2u)];
                v1 = qkv[v_base + size_t(pair * 2u + 1u)];
            }
            tg_kt[pair * 2u][kc] = rk0;
            tg_kt[pair * 2u + 1u][kc] = rk1;
            tg_v[kc][pair * 2u] = v0;
            tg_v[kc][pair * 2u + 1u] = v1;
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);

        simdgroup_float8x8 s_acc[4];
        for (int c = 0; c < 4; ++c) {
            s_acc[c] = make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
        }
        for (uint d = 0u; d < 8u; ++d) {
            for (int c = 0; c < 4; ++c) {
                simdgroup_half8x8 kt_reg;
                simdgroup_load(kt_reg, &tg_kt[d * 8u][uint(c * 8)], 36);
                simdgroup_multiply_accumulate(s_acc[c], q_reg[d], kt_reg, s_acc[c]);
            }
        }
        for (int c = 0; c < 4; ++c) {
            simdgroup_store(s_acc[c], &tg_s[sg_id][0][uint(c * 8)], 36);
        }
        simdgroup_barrier(mem_flags::mem_threadgroup);

        float scores[8];
        float m_local = -INFINITY;
        for (uint j = 0u; j < 8u; ++j) {
            const uint c = sub + j * 4u;
            const float s = (k_block + c < p.seq_len) ? (tg_s[sg_id][row_in_sg][c] * 0.125f) : -INFINITY;
            scores[j] = s;
            m_local = max(m_local, s);
        }
        m_local = max(m_local, simd_shuffle_xor(m_local, 1u));
        m_local = max(m_local, simd_shuffle_xor(m_local, 2u));

        const float m_new = max(m_prev, m_local);
        const bool need_rescale = (k_block > 0u) && (m_new > m_prev);
        const float alpha = (m_prev == -INFINITY) ? 0.0f : (need_rescale ? exp(m_prev - m_new) : 1.0f);
        if (simd_any(need_rescale)) {
            for (uint d = 0u; d < 8u; ++d) {
                simdgroup_store(o_acc[d], &tg_o[sg_id][0][d * 8u], 68);
            }
            simdgroup_barrier(mem_flags::mem_threadgroup);
            if (need_rescale) {
                for (uint j = 0u; j < 16u; ++j) {
                    tg_o[sg_id][row_in_sg][sub + j * 4u] *= alpha;
                }
            }
            simdgroup_barrier(mem_flags::mem_threadgroup);
            for (uint d = 0u; d < 8u; ++d) {
                simdgroup_load(o_acc[d], &tg_o[sg_id][0][d * 8u], 68);
            }
        }

        float l_local = 0.0f;
        for (uint j = 0u; j < 8u; ++j) {
            const uint c = sub + j * 4u;
            const float prob = (scores[j] == -INFINITY) ? 0.0f : exp(scores[j] - m_new);
            tg_p[sg_id][row_in_sg][c] = half(prob);
            l_local += prob;
        }
        l_local += simd_shuffle_xor(l_local, 1u);
        l_local += simd_shuffle_xor(l_local, 2u);
        l_prev = fma(l_prev, alpha, l_local);
        m_prev = m_new;
        simdgroup_barrier(mem_flags::mem_threadgroup);

        simdgroup_half8x8 p_reg[4];
        for (int c = 0; c < 4; ++c) {
            simdgroup_load(p_reg[c], &tg_p[sg_id][0][uint(c * 8)], 36);
        }
        for (int c = 0; c < 4; ++c) {
            for (uint d = 0u; d < 8u; ++d) {
                simdgroup_half8x8 v_reg;
                simdgroup_load(v_reg, &tg_v[uint(c * 8)][d * 8u], 68);
                simdgroup_multiply_accumulate(o_acc[d], p_reg[c], v_reg, o_acc[d]);
            }
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }

    for (uint d = 0u; d < 8u; ++d) {
        simdgroup_store(o_acc[d], &tg_o[sg_id][0][d * 8u], 68);
    }
    simdgroup_barrier(mem_flags::mem_threadgroup);

    const uint q_pos = q_block + sg_id * 8u + row_in_sg;
    if (q_pos < p.seq_len) {
        const float gate = float(gates[(size_t(b) * size_t(p.seq_len) + size_t(q_pos)) * size_t(p.heads) + size_t(h)]);
        const float inv_l = (l_prev > 1e-20f) ? (gate / l_prev) : 0.0f;
        const size_t out_base = ((size_t(b) * size_t(p.seq_len) + size_t(q_pos)) * size_t(p.heads) + size_t(h)) * 64ul;
        for (uint j = 0u; j < 16u; ++j) {
            const uint d = sub + j * 4u;
            merged_out[out_base + size_t(d)] = half(tg_o[sg_id][row_in_sg][d] * inv_l);
        }
    }
}

// Gather selected band indices from x_final [frames, num_bands, dim] (float32) -> xg [group_count, frames, dim] (half).
kernel void oxi_gather_bands_f16(
    device const float* x_final [[buffer(0)]],
    device const int* band_indices [[buffer(1)]],
    device half* xg_out [[buffer(2)]],
    constant GatherBandsParams& p [[buffer(3)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.group_count * p.frames * p.dim;
    if (gid >= total) return;

    const uint d = gid % p.dim;
    const uint rem = gid / p.dim;
    const uint frame = rem % p.frames;
    const uint g = rem / p.frames;
    const uint band = uint(band_indices[g]);

    xg_out[gid] = half(x_final[(size_t(frame) * size_t(p.num_bands) + size_t(band)) * size_t(p.dim) + size_t(d)]);
}

// Transpose mask hidden [group_count, frames, num_stems, hidden_dim] -> [group_count * num_stems, frames, hidden_dim].
kernel void oxi_transpose_mask_hidden(
    device const half* h_in [[buffer(0)]],
    device half* h_out [[buffer(1)]],
    constant TransposeMaskHiddenParams& p [[buffer(2)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.group_count * p.num_stems * p.frames * p.hidden_dim;
    if (gid >= total) return;

    const uint d = gid % p.hidden_dim;
    const uint rem1 = gid / p.hidden_dim;
    const uint frame = rem1 % p.frames;
    const uint gs = rem1 / p.frames;
    const uint g = gs / p.num_stems;
    const uint s = gs % p.num_stems;

    const size_t src = (((size_t(g) * size_t(p.frames) + size_t(frame)) * size_t(p.num_stems) + size_t(s)) * size_t(p.hidden_dim)) + size_t(d);
    h_out[gid] = h_in[src];
}

// Compute GLU(pre_glu [group_count * num_stems, frames, 2 * w_in]) and scatter into masks [num_stems, frames, total_in].
kernel void oxi_glu_scatter_masks(
    device const float* pre_glu [[buffer(0)]],
    device const int* band_dest_offsets [[buffer(1)]],
    device float* masks_out [[buffer(2)]],
    constant GluScatterParams& p [[buffer(3)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.group_count * p.num_stems * p.frames * p.w_in;
    if (gid >= total) return;

    const uint col = gid % p.w_in;
    const uint rem1 = gid / p.w_in;
    const uint frame = rem1 % p.frames;
    const uint gs = rem1 / p.frames;
    const uint g = gs / p.num_stems;
    const uint s = gs % p.num_stems;

    const size_t src_base = (size_t(gs) * size_t(p.frames) + size_t(frame)) * size_t(p.w_in * 2u);
    const float a_val = pre_glu[src_base + size_t(col)];
    const float b_val = pre_glu[src_base + size_t(p.w_in + col)];
    const float sig_b = float(half(1.0f / (1.0f + exp(-b_val))));
    const float glu = float(half(a_val)) * sig_b;

    const uint dest_off = uint(band_dest_offsets[g]) + col;
    const size_t dst = (size_t(s) * size_t(p.frames) + size_t(frame)) * size_t(p.total_in) + size_t(dest_off);
    masks_out[dst] = glu;
}

// Complex multiply mix_spec [channels, freqs, frames] (float2) by masks [num_stems, frames, freqs, channels, 2]
// -> stem_specs [num_stems, channels, freqs, frames] (float2).
kernel void oxi_apply_complex_masks(
    device const float2* mix_spec [[buffer(0)]],
    device const float* masks [[buffer(1)]],
    device float2* stem_specs [[buffer(2)]],
    constant ComplexMaskParams& p [[buffer(3)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint bins_per_stem = p.channels * p.freqs * p.frames;
    const uint total = p.num_stems * bins_per_stem;
    if (gid >= total) return;

    const uint s = gid / bins_per_stem;
    const uint rem1 = gid % bins_per_stem;
    const uint frame = rem1 % p.frames;
    const uint rem2 = rem1 / p.frames;
    const uint freq = rem2 % p.freqs;
    const uint ch = rem2 / p.freqs;

    const float2 m = mix_spec[rem1];
    const size_t total_in = size_t(p.freqs) * size_t(p.channels) * 2ul;
    const size_t mask_idx = (size_t(s) * size_t(p.frames) + size_t(frame)) * total_in
        + (size_t(freq) * size_t(p.channels) + size_t(ch)) * 2ul;
    const float kr = masks[mask_idx];
    const float ki = masks[mask_idx + 1ul];

    stem_specs[gid] = float2(fma(m.x, kr, -m.y * ki), fma(m.x, ki, m.y * kr));
}

// Sum CSR-grouped sub-stems [S_active, bins_per_stem] -> [num_groups, bins_per_stem] on GPU before iSTFT.
kernel void oxi_fold_stem_groups(
    device const float2* raw_specs [[buffer(0)]],
    device const int* group_offsets [[buffer(1)]],
    device const int* group_members [[buffer(2)]],
    device float2* folded_specs [[buffer(3)]],
    constant FoldGroupsParams& p [[buffer(4)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.num_groups * p.bins_per_stem;
    if (gid >= total) return;

    const uint g = gid / p.bins_per_stem;
    const uint bin = gid % p.bins_per_stem;

    const int start = group_offsets[g];
    const int end = group_offsets[g + 1u];
    float2 sum_val = float2(0.0f);
    for (int i = start; i < end; ++i) {
        const uint member_s = uint(group_members[i]);
        sum_val += raw_specs[size_t(member_s) * size_t(p.bins_per_stem) + size_t(bin)];
    }
    folded_specs[gid] = sum_val;
}
