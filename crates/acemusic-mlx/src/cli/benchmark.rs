//! Pure-Rust Apple Silicon Metal kernel microbenchmarks & end-to-end generation + 12/16-stem Null-Test suite.

use std::path::Path;
use std::time::Instant;

use acemusic_mlx::{probe_hardware, AceMusicEngine, EngineConfig, GenerationRequest};
use half::f16;
use serde_json::{json, Value};

use crate::generated_mix::prepare_generated_mix;
use crate::metal::dsp_ops::gpu_resample_rational;
use crate::metal::roformer_ops::{encode_flash_rope_gated_attn_d64, CsrBandSplitBuffers};
use crate::metal::{MetalContext, StemError, StemResult};
use crate::stems::audio_file::deinterleave_stereo;
use crate::stems::taxonomy::DEFAULT_BANDS;
use crate::stems::{HierarchicalRoFormerSeparator, StemMode};
use crate::weights::ensure_roformer_stem_weights;

fn snr_db(reference: &[f32], estimate: &[f32]) -> f64 {
    let mut sig_p = 1e-20_f64;
    let mut err_p = 1e-20_f64;
    for (&r, &e) in reference.iter().zip(estimate.iter()) {
        let rf = r as f64;
        let df = rf - (e as f64);
        sig_p += rf * rf;
        err_p += df * df;
    }
    let n = reference.len().max(1) as f64;
    ((10.0 * ((sig_p / n) / (err_p / n)).log10()) * 100.0).round() / 100.0
}

pub fn run_kernel_microbenchmarks() -> StemResult<Value> {
    let ctx = MetalContext::new()?;

    // 1. 62-band CSR BandSplit RMSNorm + SIMD MMA [862, 4100] -> [862, 62, 256]
    let dim_inputs: Vec<usize> = DEFAULT_BANDS.iter().map(|&f| f * 4).collect();
    let total_in: usize = dim_inputs.iter().sum();
    let dim = 256usize;
    let bt = 862usize;
    let gammas: Vec<Vec<f32>> = dim_inputs.iter().map(|&b| vec![1.0_f32; b]).collect();
    let weights: Vec<Vec<f16>> = dim_inputs
        .iter()
        .map(|&b| vec![f16::from_f32(0.02); dim * b])
        .collect();
    let biases: Vec<Vec<f32>> = dim_inputs.iter().map(|_| vec![0.0_f32; dim]).collect();
    let csr = CsrBandSplitBuffers::new(&ctx, &dim_inputs, dim, &gammas, &weights, &biases);

    let x_buf = ctx.alloc_f32(&vec![0.25_f32; bt * total_in]);
    let norm_buf = ctx.alloc_empty(bt * total_in * 2);
    let out_buf = ctx.alloc_empty(bt * DEFAULT_BANDS.len() * dim * 4);

    for _ in 0..4 {
        objc::rc::autoreleasepool(|| -> StemResult<()> {
            let cmd = ctx.queue().new_command_buffer();
            let enc = cmd.new_compute_command_encoder();
            csr.encode(&ctx, enc, &x_buf, &norm_buf, &out_buf, bt)?;
            enc.end_encoding();
            cmd.commit();
            cmd.wait_until_completed();
            Ok(())
        })?;
    }
    let t_csr = Instant::now();
    let csr_iters = 20usize;
    for _ in 0..csr_iters {
        objc::rc::autoreleasepool(|| -> StemResult<()> {
            let cmd = ctx.queue().new_command_buffer();
            let enc = cmd.new_compute_command_encoder();
            csr.encode(&ctx, enc, &x_buf, &norm_buf, &out_buf, bt)?;
            enc.end_encoding();
            cmd.commit();
            cmd.wait_until_completed();
            Ok(())
        })?;
    }
    let csr_ms = (t_csr.elapsed().as_secs_f64() * 1000.0) / (csr_iters as f64);

    // 2. Fused RoPE + FlashAttention-2 (D=64) + Sigmoid Gate on Time Axial shape [62, 1101, 8, 64]
    let (b_attn, seq_attn, heads) = (62usize, 1101usize, 8usize);
    let qkv_buf = ctx.alloc_f16(&vec![
        f16::from_f32(0.05);
        b_attn * seq_attn * 3 * heads * 64
    ]);
    let gates_buf = ctx.alloc_f16(&vec![f16::from_f32(0.5); b_attn * seq_attn * heads]);
    let freqs_buf = ctx.alloc_f32(&vec![0.01_f32; 32]);
    let merged_buf = ctx.alloc_empty(b_attn * seq_attn * heads * 64 * 2);

    for _ in 0..3 {
        objc::rc::autoreleasepool(|| -> StemResult<()> {
            let cmd = ctx.queue().new_command_buffer();
            let enc = cmd.new_compute_command_encoder();
            encode_flash_rope_gated_attn_d64(
                &ctx,
                enc,
                &qkv_buf,
                &gates_buf,
                &freqs_buf,
                &merged_buf,
                b_attn,
                seq_attn,
                heads,
            )?;
            enc.end_encoding();
            cmd.commit();
            cmd.wait_until_completed();
            Ok(())
        })?;
    }
    let t_attn = Instant::now();
    let attn_iters = 15usize;
    for _ in 0..attn_iters {
        objc::rc::autoreleasepool(|| -> StemResult<()> {
            let cmd = ctx.queue().new_command_buffer();
            let enc = cmd.new_compute_command_encoder();
            encode_flash_rope_gated_attn_d64(
                &ctx,
                enc,
                &qkv_buf,
                &gates_buf,
                &freqs_buf,
                &merged_buf,
                b_attn,
                seq_attn,
                heads,
            )?;
            enc.end_encoding();
            cmd.commit();
            cmd.wait_until_completed();
            Ok(())
        })?;
    }
    let attn_ms = (t_attn.elapsed().as_secs_f64() * 1000.0) / (attn_iters as f64);

    // 3. Zero-Phase Kaiser Polyphase Resampler 48 kHz -> 44.1 kHz on 180s stereo song
    let song_3m = vec![0.1_f32; 2 * 48_000 * 180];
    let _ = gpu_resample_rational(
        &ctx,
        &song_3m,
        2,
        48_000 * 180,
        147,
        160,
        Some(44_100 * 180),
    )?;
    let t_rs = Instant::now();
    let rs_iters = 5usize;
    for _ in 0..rs_iters {
        let _ = gpu_resample_rational(
            &ctx,
            &song_3m,
            2,
            48_000 * 180,
            147,
            160,
            Some(44_100 * 180),
        )?;
    }
    let rs_ms = (t_rs.elapsed().as_secs_f64() * 1000.0) / (rs_iters as f64);

    Ok(json!({
        "roformer_62band_csr_split_ms": (csr_ms * 1000.0).round() / 1000.0,
        "roformer_flash_rope_gated_attn_ms": (attn_ms * 1000.0).round() / 1000.0,
        "gpu_polyphase_resample_180s_stereo_ms": (rs_ms * 1000.0).round() / 1000.0,
    }))
}

pub fn run_benchmark(models_dir: &Path, duration_s: f32, kernels_only: bool) -> StemResult<Value> {
    let hw = probe_hardware().map_err(|e| StemError::Metal(e.to_string()))?;
    let micro = run_kernel_microbenchmarks()?;
    if kernels_only {
        return Ok(json!({
            "hardware": hw,
            "kernel_microbenchmarks": micro,
        }));
    }

    let engine = AceMusicEngine::new(Some(models_dir), EngineConfig::default())
        .map_err(|e| StemError::Weights(e.to_string()))?;
    let warmup_req = GenerationRequest {
        prompt: "mellow ambient lofi Rhodes piano loop, soft brushed drums, instrumental".into(),
        instrumental: true,
        duration_seconds: 6.0,
        bpm: Some(120.0),
        seed: Some(7),
        ..Default::default()
    };
    let _ = engine
        .generate(&warmup_req)
        .map_err(|e| StemError::Metal(e.to_string()))?;

    let song_req = GenerationRequest {
        prompt: "Modern indie pop song with clear female lead vocal, backing harmonies, acoustic guitar, piano, bass, and drums".into(),
        lyrics: "[Chorus]\nWe chase the golden horizon\nSinging under neon skies".into(),
        instrumental: false,
        duration_seconds: duration_s,
        bpm: Some(120.0),
        time_signature: Some((4, 4)),
        seed: Some(42),
        ..Default::default()
    };
    let mut gen_out = engine
        .generate(&song_req)
        .map_err(|e| StemError::Metal(e.to_string()))?;
    if !hw.keep_all_models_resident {
        engine.unload_all();
    }

    ensure_roformer_stem_weights(models_dir, true)?;
    prepare_generated_mix(&mut gen_out)?;
    let (mix_ch_first, frames) = deinterleave_stereo(&gen_out.pcm_interleaved_f32)?;
    let mut sep = HierarchicalRoFormerSeparator::new(models_dir);

    // Warm up RoFormer Metal command buffers
    let _ = sep.separate(
        &mix_ch_first,
        frames,
        gen_out.sample_rate,
        StemMode::TwelveStem,
        true,
        true,
        None,
        None,
    )?;

    let mut report = json!({
        "hardware": hw,
        "kernel_microbenchmarks": micro,
        "ace_music_v1_generation_native": gen_out.metrics,
    });

    for mode in [StemMode::TwelveStem, StemMode::SixteenStem] {
        let t0 = Instant::now();
        let stems = sep.separate(
            &mix_ch_first,
            frames,
            gen_out.sample_rate,
            mode,
            true,
            true,
            None,
            None,
        )?;
        let wall_s = t0.elapsed().as_secs_f64();

        let mut summed = vec![0.0_f32; mix_ch_first.len()];
        let mut stem_summary = Vec::with_capacity(stems.len());
        for s in &stems {
            for (acc, &v) in summed.iter_mut().zip(s.pcm_stereo_ch_first.iter()) {
                *acc += v;
            }
            stem_summary.push(json!({
                "name": s.name,
                "rms_dbfs": (s.rms_dbfs * 100.0).round() / 100.0,
            }));
        }

        let null_snr = snr_db(&mix_ch_first, &summed);
        let max_abs_err = mix_ch_first
            .iter()
            .zip(summed.iter())
            .map(|(&a, &b)| (a - b).abs())
            .fold(0.0_f32, f32::max);

        let key = format!("separation_{}", mode.as_str().replace('-', "_"));
        report.as_object_mut().unwrap().insert(
            key,
            json!({
                "engine": "pure-rust-metal",
                "wall_seconds": (wall_s * 1000.0).round() / 1000.0,
                "audio_seconds": gen_out.duration_seconds,
                "speed_x_realtime": ((gen_out.duration_seconds as f64 / wall_s.max(1e-3)) * 100.0).round() / 100.0,
                "active_tracks_returned": stems.len(),
                "mix_conservation_snr_db": null_snr,
                "mix_max_abs_error": max_abs_err,
                "stems": stem_summary,
            }),
        );
    }

    Ok(report)
}
