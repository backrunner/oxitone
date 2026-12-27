#include <metal_stdlib>
using namespace metal;

struct StftParams {
    uint channels;
    uint in_samples;
    uint num_frames;
    uint hop_size;
    uint zero_dc;
};

struct ResampleParams {
    uint channels;
    uint in_len;
    uint out_len;
    uint up;
    uint down;
    uint taps;
    uint phases;
};

struct WienerParams {
    uint bins;
    uint k_stems;
};

inline uint reflect_index(int raw, int n) {
    if (n <= 1) return 0u;
    int idx = raw;
    int limit = n - 1;
    while (idx < 0 || idx > limit) {
        if (idx < 0) idx = -idx;
        if (idx > limit) idx = 2 * limit - idx;
    }
    return uint(idx);
}

inline uint bitrev11(uint x) {
    return reverse_bits(x) >> 21;
}

// 1 threadgroup (256 threads) computes 1 centered 2048-pt Hann STFT frame -> 1025 complex bins.
// Grid: (256, num_frames, channels), Threadgroup: (256, 1, 1)
kernel void oxi_stft_2048(
    device const float* audio [[buffer(0)]],
    device const float* window [[buffer(1)]],
    device float2* spec_out [[buffer(2)]],
    constant StftParams& p [[buffer(3)]],
    uint tid [[thread_index_in_threadgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint frame = tg_pos.y;
    const uint ch = tg_pos.z;
    if (frame >= p.num_frames || ch >= p.channels) return;

    threadgroup float2 tg_fft[2048];

    const int frame_start = int(frame * p.hop_size) - 1024;
    const size_t ch_base = size_t(ch) * size_t(p.in_samples);

    for (uint k = tid; k < 2048u; k += 256u) {
        uint src_idx = reflect_index(frame_start + int(k), int(p.in_samples));
        float sample = audio[ch_base + size_t(src_idx)] * window[k];
        tg_fft[bitrev11(k)] = float2(sample, 0.0f);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    for (uint stage = 1u; stage <= 11u; ++stage) {
        const uint half_m = 1u << (stage - 1u);
        const uint m = half_m << 1u;
        const float angle_step = -2.0f * M_PI_F / float(m);

        for (uint bf = tid; bf < 1024u; bf += 256u) {
            const uint group = bf / half_m;
            const uint pos = bf & (half_m - 1u);
            const uint i0 = group * m + pos;
            const uint i1 = i0 + half_m;

            float cs;
            float sn = precise::sincos(angle_step * float(pos), cs);
            const float2 u = tg_fft[i0];
            const float2 v = tg_fft[i1];
            const float2 tw_v = float2(fma(v.x, cs, -v.y * sn), fma(v.x, sn, v.y * cs));
            tg_fft[i0] = u + tw_v;
            tg_fft[i1] = u - tw_v;
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }

    for (uint f = tid; f < 1025u; f += 256u) {
        const size_t out_idx = (size_t(ch) * 1025ul + size_t(f)) * size_t(p.num_frames) + size_t(frame);
        spec_out[out_idx] = tg_fft[f];
    }
}

// 1 threadgroup (256 threads) computes 1 inverse 2048-pt real FFT frame from 1025 Hermitian bins.
// Grid: (256, num_frames, channels), Threadgroup: (256, 1, 1)
kernel void oxi_irfft_2048(
    device const float2* spec_in [[buffer(0)]],
    device float* frames_out [[buffer(1)]],
    constant StftParams& p [[buffer(2)]],
    uint tid [[thread_index_in_threadgroup]],
    uint3 tg_pos [[threadgroup_position_in_grid]]
) {
    const uint frame = tg_pos.y;
    const uint ch = tg_pos.z;
    if (frame >= p.num_frames || ch >= p.channels) return;

    threadgroup float2 tg_fft[2048];

    for (uint k = tid; k < 2048u; k += 256u) {
        float2 val;
        if (k == 0u && p.zero_dc != 0u) {
            val = float2(0.0f, 0.0f);
        } else if (k <= 1024u) {
            const size_t idx = (size_t(ch) * 1025ul + size_t(k)) * size_t(p.num_frames) + size_t(frame);
            val = spec_in[idx];
        } else {
            const uint sym = 2048u - k;
            const size_t idx = (size_t(ch) * 1025ul + size_t(sym)) * size_t(p.num_frames) + size_t(frame);
            float2 s = spec_in[idx];
            val = float2(s.x, -s.y);
        }
        tg_fft[bitrev11(k)] = val;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    for (uint stage = 1u; stage <= 11u; ++stage) {
        const uint half_m = 1u << (stage - 1u);
        const uint m = half_m << 1u;
        const float angle_step = 2.0f * M_PI_F / float(m);

        for (uint bf = tid; bf < 1024u; bf += 256u) {
            const uint group = bf / half_m;
            const uint pos = bf & (half_m - 1u);
            const uint i0 = group * m + pos;
            const uint i1 = i0 + half_m;

            float cs;
            float sn = precise::sincos(angle_step * float(pos), cs);
            const float2 u = tg_fft[i0];
            const float2 v = tg_fft[i1];
            const float2 tw_v = float2(fma(v.x, cs, -v.y * sn), fma(v.x, sn, v.y * cs));
            tg_fft[i0] = u + tw_v;
            tg_fft[i1] = u - tw_v;
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }

    const size_t out_base = (size_t(ch) * size_t(p.num_frames) + size_t(frame)) * 2048ul;
    constexpr float inv_n = 1.0f / 2048.0f;
    for (uint k = tid; k < 2048u; k += 256u) {
        frames_out[out_base + size_t(k)] = tg_fft[k].x * inv_n;
    }
}

// Centered squared-Hann NOLA synthesis: frames [channels, num_frames, 2048] -> audio [channels, out_samples].
kernel void oxi_istft_overlap_add_2048(
    device const float* frames [[buffer(0)]],
    device const float* window [[buffer(1)]],
    device float* audio [[buffer(2)]],
    constant StftParams& p [[buffer(3)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.channels * p.in_samples;
    if (gid >= total) return;

    const uint ch = gid / p.in_samples;
    const int sample = int(gid % p.in_samples) + 1024;
    const int hop = int(p.hop_size);
    const int first = max(0, (sample - 2048 + hop) / hop);
    const int last = min(int(p.num_frames) - 1, sample / hop);

    float signal = 0.0f;
    float norm = 0.0f;
    const size_t ch_base = size_t(ch) * size_t(p.num_frames);
    for (int frame = first; frame <= last; ++frame) {
        const int offset = sample - frame * hop;
        const float w = window[offset];
        const float val = frames[(ch_base + size_t(frame)) * 2048ul + size_t(offset)];
        signal = fma(val, w, signal);
        norm = fma(w, w, norm);
    }
    audio[gid] = (norm > 1e-12f) ? (signal / norm) : 0.0f;
}

// Zero-phase Kaiser polyphase rational resampler (e.g. 147:160 and 160:147 for 48 kHz <-> 44.1 kHz).
kernel void oxi_polyphase_resample_1d(
    device const float* x [[buffer(0)]],
    device const float* table [[buffer(1)]],
    device float* y [[buffer(2)]],
    constant ResampleParams& p [[buffer(3)]],
    uint gid [[thread_position_in_grid]]
) {
    const uint total = p.channels * p.out_len;
    if (gid >= total) return;

    const uint ch = gid / p.out_len;
    // Exact rational clock. Only the kernel lookup is interpolated for
    // ratios with more phases than the shared sinc table.
    const ulong time = ulong(gid % p.out_len) * ulong(p.down);
    const ulong pos = (time % p.up) * ulong(p.phases);
    const uint phase = uint(pos / p.up);
    const float alpha = float(pos % p.up) / float(p.up);
    const long first = long(time / p.up) + 1L - long(p.taps / 2u);
    const size_t x_off = size_t(ch) * size_t(p.in_len);
    const size_t t_off = size_t(phase) * size_t(p.taps);
    float acc = 0.0f;
    for (uint k = 0u; k < p.taps; ++k) {
        const long idx = first + long(k);
        if (idx < 0 || idx >= long(p.in_len)) continue;
        float w = table[t_off + k];
        if (alpha != 0.0f) w = mix(w, table[t_off + p.taps + k], alpha);
        acc = fma(x[x_off + size_t(idx)], w, acc);
    }
    y[gid] = acc;
}

// Phase-accurate multi-target Complex Wiener apportionment with exact residual conservation.
kernel void oxi_complex_wiener_apportion(
    device const float2* target_bus [[buffer(0)]],
    device const float2* raw_estimates [[buffer(1)]],
    device float2* apportioned [[buffer(2)]],
    device float2* residual [[buffer(3)]],
    constant WienerParams& p [[buffer(4)]],
    uint bin [[thread_position_in_grid]]
) {
    if (bin >= p.bins) return;
    const float2 target = target_bus[bin];

    float2 sum_vec = float2(0.0f);
    float sum_mag = 0.0f;
    for (uint k = 0u; k < p.k_stems; ++k) {
        const float2 est = raw_estimates[size_t(k) * size_t(p.bins) + size_t(bin)];
        sum_vec += est;
        sum_mag += sqrt(fma(est.x, est.x, fma(est.y, est.y, 1e-12f)));
    }

    const float target_mag = sqrt(fma(target.x, target.x, fma(target.y, target.y, 1e-12f)));
    const float sum_vec_mag = sqrt(fma(sum_vec.x, sum_vec.x, fma(sum_vec.y, sum_vec.y, 1e-12f)));
    const float scale = (sum_vec_mag > target_mag) ? (target_mag / max(sum_mag, sum_vec_mag)) : 1.0f;

    float2 out_sum = float2(0.0f);
    for (uint k = 0u; k < p.k_stems; ++k) {
        const size_t at = size_t(k) * size_t(p.bins) + size_t(bin);
        const float2 app = raw_estimates[at] * scale;
        apportioned[at] = app;
        out_sum += app;
    }
    residual[bin] = target - out_sum;
}
