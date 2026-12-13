use super::*;
use crate::metal::context::read_buffer_vec;

fn snr_db(reference: &[f32], estimate: &[f32]) -> f64 {
    assert_eq!(reference.len(), estimate.len());
    let mut sig = 1e-18_f64;
    let mut err = 1e-18_f64;
    for (&r, &e) in reference.iter().zip(estimate.iter()) {
        let rf = r as f64;
        let df = rf - (e as f64);
        sig += rf * rf;
        err += df * df;
    }
    10.0 * (sig / err).log10()
}

fn det_val(seed: usize, scale: f32) -> f32 {
    let u = ((seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) >> 16) & 0x7FFF) as f32;
    ((u / 16383.5) - 1.0) * scale
}

#[test]
fn csr_band_split_matches_cpu_reference() {
    let ctx = MetalContext::new().expect("MetalContext");
    let bands = [8usize, 8, 16, 48, 128];
    let dim = 64usize;
    let bt = 20usize;
    let total_in: usize = bands.iter().sum();

    let gammas: Vec<Vec<f32>> = bands.iter().map(|&b| vec![1.1_f32; b]).collect();
    let weights: Vec<Vec<f16>> = bands
        .iter()
        .enumerate()
        .map(|(bi, &b)| {
            (0..dim * b)
                .map(|i| f16::from_f32(det_val(bi * 9999 + i + 1, 0.15)))
                .collect()
        })
        .collect();
    let biases: Vec<Vec<f32>> = (0..bands.len())
        .map(|bi| (0..dim).map(|d| det_val(bi * 777 + d + 5, 0.03)).collect())
        .collect();

    let x: Vec<f32> = (0..bt * total_in).map(|i| det_val(i + 42, 1.2)).collect();
    let csr = CsrBandSplitBuffers::new(&ctx, &bands, dim, &gammas, &weights, &biases);

    let y_metal = objc::rc::autoreleasepool(|| {
        let x_buf = ctx.alloc_f32(&x);
        let norm_buf = ctx.alloc_empty(bt * total_in * 2);
        let out_buf = ctx.alloc_empty(bt * bands.len() * dim * 4);
        let cmd = ctx.queue().new_command_buffer();
        let enc = cmd.new_compute_command_encoder();
        csr.encode(&ctx, enc, &x_buf, &norm_buf, &out_buf, bt)
            .unwrap();
        enc.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();
        read_buffer_vec::<f32>(&out_buf, bt * bands.len() * dim)
    });

    let mut y_ref = vec![0.0_f32; bt * bands.len() * dim];
    for t in 0..bt {
        let mut off = 0usize;
        for (bi, &b_len) in bands.iter().enumerate() {
            let sub = &x[t * total_in + off..t * total_in + off + b_len];
            off += b_len;
            let sq: f32 = sub.iter().map(|v| v * v).sum();
            let scale = (b_len as f32).sqrt() / sq.max(1e-24).sqrt();
            for d in 0..dim {
                let mut acc = biases[bi][d];
                for k in 0..b_len {
                    let normed = sub[k] * scale * gammas[bi][k];
                    acc += normed * weights[bi][d * b_len + k].to_f32();
                }
                y_ref[(t * bands.len() + bi) * dim + d] = acc;
            }
        }
    }

    let snr = snr_db(&y_ref, &y_metal);
    assert!(snr > 55.0, "CSR BandSplit SNR too low: {snr:.2} dB");
}

#[test]
fn flash_rope_gated_attention_matches_cpu_reference() {
    let ctx = MetalContext::new().expect("MetalContext");
    let (batch, seq_len, heads, dim_head) = (2usize, 37usize, 4usize, 64usize);
    let qkv_f16: Vec<f16> = (0..batch * seq_len * 3 * heads * dim_head)
        .map(|i| f16::from_f32(det_val(i + 101, 0.4)))
        .collect();
    let gates_f16: Vec<f16> = (0..batch * seq_len * heads)
        .map(|i| f16::from_f32(0.5 + det_val(i + 303, 0.4)))
        .collect();
    let freqs: Vec<f32> = (0..32).map(|i| 0.02 * ((i + 1) as f32)).collect();

    let y_metal: Vec<f32> = objc::rc::autoreleasepool(|| {
        let qkv_b = ctx.alloc_f16(&qkv_f16);
        let gates_b = ctx.alloc_f16(&gates_f16);
        let freqs_b = ctx.alloc_f32(&freqs);
        let out_b = ctx.alloc_empty(batch * seq_len * heads * dim_head * 2);
        let cmd = ctx.queue().new_command_buffer();
        let enc = cmd.new_compute_command_encoder();
        encode_flash_rope_gated_attn_d64(
            &ctx, enc, &qkv_b, &gates_b, &freqs_b, &out_b, batch, seq_len, heads,
        )
        .unwrap();
        enc.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();
        read_buffer_vec::<f16>(&out_b, batch * seq_len * heads * dim_head)
            .into_iter()
            .map(f16::to_f32)
            .collect()
    });

    let apply_rope = |pos: usize, vec64: &[f32]| -> Vec<f32> {
        let mut out = vec![0.0_f32; 64];
        for p in 0..32 {
            let ang = (pos as f32) * freqs[p];
            let (sn, cs) = ang.sin_cos();
            let x0 = vec64[p * 2];
            let x1 = vec64[p * 2 + 1];
            out[p * 2] = x0 * cs - x1 * sn;
            out[p * 2 + 1] = x0 * sn + x1 * cs;
        }
        out
    };

    let mut y_ref = vec![0.0_f32; batch * seq_len * heads * dim_head];
    for b in 0..batch {
        for h in 0..heads {
            let mut q_rot = Vec::with_capacity(seq_len);
            let mut k_rot = Vec::with_capacity(seq_len);
            let mut v_all = Vec::with_capacity(seq_len);
            for s in 0..seq_len {
                let base_q = (((b * seq_len + s) * 3) * heads + h) * 64;
                let base_k = (((b * seq_len + s) * 3 + 1) * heads + h) * 64;
                let base_v = (((b * seq_len + s) * 3 + 2) * heads + h) * 64;
                let qv: Vec<f32> = qkv_f16[base_q..base_q + 64]
                    .iter()
                    .map(|x| x.to_f32())
                    .collect();
                let kv: Vec<f32> = qkv_f16[base_k..base_k + 64]
                    .iter()
                    .map(|x| x.to_f32())
                    .collect();
                let vv: Vec<f32> = qkv_f16[base_v..base_v + 64]
                    .iter()
                    .map(|x| x.to_f32())
                    .collect();
                q_rot.push(apply_rope(s, &qv));
                k_rot.push(apply_rope(s, &kv));
                v_all.push(vv);
            }
            for qi in 0..seq_len {
                let mut scores = vec![0.0_f32; seq_len];
                let mut max_s = f32::NEG_INFINITY;
                for ki in 0..seq_len {
                    let dot: f32 = q_rot[qi]
                        .iter()
                        .zip(k_rot[ki].iter())
                        .map(|(a, b)| a * b)
                        .sum();
                    scores[ki] = dot * 0.125;
                    max_s = max_s.max(scores[ki]);
                }
                let probs: Vec<f32> = scores.iter().map(|&s| (s - max_s).exp()).collect();
                let sum_p: f32 = probs.iter().sum();
                let gate = gates_f16[(b * seq_len + qi) * heads + h].to_f32();
                let out_base = ((b * seq_len + qi) * heads + h) * 64;
                for d in 0..64 {
                    let mut acc = 0.0_f32;
                    for ki in 0..seq_len {
                        acc += (probs[ki] / sum_p) * v_all[ki][d];
                    }
                    y_ref[out_base + d] = acc * gate;
                }
            }
        }
    }

    let snr = snr_db(&y_ref, &y_metal);
    assert!(
        snr > 55.0,
        "FlashAttention-2 + RoPE + Gate SNR too low: {snr:.2} dB"
    );
}
