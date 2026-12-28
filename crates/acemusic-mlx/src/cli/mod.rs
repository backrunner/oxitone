//! CLI entrypoints for `oxitone-acemusic-mlx` (`setup`, `daemon`, `mcp-stdio`, `install`, `doctor`, `benchmark`).

pub mod benchmark;

use std::path::PathBuf;
use std::time::Duration;

use acemusic_mlx::{
    ensure_flash_weights, probe_hardware, resolve_flash_dir, AceMusicEngine, EngineConfig,
    GenerationRequest,
};
use serde_json::json;

use crate::generated_mix::prepare_generated_mix;
use crate::service::schema::resolve_user_generators_path;
use crate::service::stdio_proxy::{
    ensure_daemon_running, http_request_json, resolve_daemon_host_port,
};
use crate::service::{
    default_models_dir, default_plugin_cache_dir, install_user_generator, run_mcp_stdio_proxy,
    serve_daemon, uninstall_user_generator, DEFAULT_DAEMON_HOST, DEFAULT_DAEMON_PORT,
};
use crate::stems::audio_file::write_mix_wav_f32_atomic;
use crate::stems::{
    read_audio_stereo, sanitize_stem_filename, write_stem_wav_f32_atomic,
    HierarchicalRoFormerSeparator, StemMode,
};
use crate::weights::ensure_roformer_stem_weights;

fn parse_flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn has_switch(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

pub fn run_from_env() {
    let args: Vec<String> = std::env::args().collect();
    run_with_args(&args);
}

pub fn run_with_args(args: &[String]) {
    let subcmd = args.get(1).map(String::as_str).unwrap_or("help");
    let rest = if args.len() > 2 { &args[2..] } else { &[] };
    let models_dir = parse_flag(rest, "--models-dir")
        .map(PathBuf::from)
        .unwrap_or_else(default_models_dir);

    match subcmd {
        "install" => {
            let cfg = parse_flag(rest, "--config").map(PathBuf::from);
            let url = parse_flag(rest, "--daemon-url");
            let path = install_user_generator(cfg.as_deref(), url.as_deref())
                .expect("Failed to register generator manifest");
            println!(
                "Registered oxitone.ace-music-v1 in Oxitone DAW config: {}",
                path.display()
            );
        }
        "uninstall" => {
            let cfg = parse_flag(rest, "--config").map(PathBuf::from);
            let (path, removed) = uninstall_user_generator(cfg.as_deref())
                .expect("Failed to update generator manifest");
            if removed {
                println!("Removed oxitone.ace-music-v1 from {}", path.display());
            } else {
                println!("Plugin was not registered in {}", path.display());
            }
        }
        "setup" => {
            let precision = parse_flag(rest, "--precision").unwrap_or_else(|| "4-bit".into());
            let bits = if precision == "8-bit" { 8 } else { 4 };
            let stems_only = has_switch(rest, "--stems-only");
            let prune_ckpt = has_switch(rest, "--prune-raw-ckpt");

            let flash_path = if stems_only {
                None
            } else {
                Some(
                    ensure_flash_weights(Some(&models_dir), bits)
                        .expect("Failed to setup ACE-Music-V1-Flash weights"),
                )
            };
            let stems_path = ensure_roformer_stem_weights(&models_dir, !prune_ckpt)
                .expect("Failed to setup RoFormer stem weights");
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": true,
                    "flashDir": flash_path,
                    "stemsMlxDir": stems_path,
                }))
                .unwrap()
            );
        }
        "daemon" | "serve" => {
            if has_switch(rest, "--ensure") {
                let custom = parse_flag(rest, "--daemon-url");
                let (h, p) = resolve_daemon_host_port(custom.as_deref());
                let (_, spawned) = ensure_daemon_running(&h, p, Some(&models_dir))
                    .expect("Failed to ensure resident daemon");
                println!("Daemon ready at http://{h}:{p} (spawned={spawned})");
                return;
            }
            let host = parse_flag(rest, "--host").unwrap_or_else(|| DEFAULT_DAEMON_HOST.into());
            let port: u16 = parse_flag(rest, "--port")
                .and_then(|s| s.parse().ok())
                .unwrap_or(DEFAULT_DAEMON_PORT);
            let staging = parse_flag(rest, "--staging-dir").map(PathBuf::from);
            serve_daemon(&host, port, models_dir, staging);
        }
        "mcp-stdio" => {
            let daemon_url = parse_flag(rest, "--daemon-url");
            run_mcp_stdio_proxy(daemon_url.as_deref(), Some(&models_dir));
        }
        "doctor" => {
            let custom = parse_flag(rest, "--daemon-url");
            let (host, port) = resolve_daemon_host_port(custom.as_deref());
            let health = http_request_json(
                &host,
                port,
                "GET",
                "/health",
                None,
                Duration::from_millis(800),
            )
            .ok();
            let hw = probe_hardware();
            let flash = resolve_flash_dir(Some(&models_dir), 4);
            let stems_ok = models_dir
                .join("stems-mlx/anchor_4stem_fp16.safetensors")
                .is_file()
                && models_dir
                    .join("stems-mlx/mega_suno_fp16.safetensors")
                    .is_file();
            let exe = std::env::current_exe().ok();
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": hw.is_ok() && flash.is_ok() && stems_ok,
                    "engine": "pure-rust-metal-and-cpp20-libmlx",
                    "pythonDependency": false,
                    "nativeBinary": exe,
                    "dawConfigPath": resolve_user_generators_path(None),
                    "pluginCacheDir": default_plugin_cache_dir(),
                    "modelCacheDir": models_dir,
                    "resolvedFlashDir": flash.ok(),
                    "stemsWeightsReady": stems_ok,
                    "hardware": hw.ok(),
                    "daemonUrl": format!("http://{host}:{port}"),
                    "daemonRunning": health.as_ref().and_then(|v| v.get("ok")).and_then(|v| v.as_bool()).unwrap_or(false),
                    "daemonHealth": health,
                }))
                .unwrap()
            );
        }
        "generate" => {
            let prompt = parse_flag(rest, "--prompt").unwrap_or_else(|| {
                "warm relaxing late-night lofi hip hop, dusty Rhodes electric piano, soft brushed drums, upright bass, instrumental".into()
            });
            let duration: f32 = parse_flag(rest, "--duration")
                .and_then(|s| s.parse().ok())
                .unwrap_or(12.0);
            let bpm: Option<f32> = parse_flag(rest, "--bpm").and_then(|s| s.parse().ok());
            let seed: Option<u64> = parse_flag(rest, "--seed").and_then(|s| s.parse().ok());
            let out_path = PathBuf::from(
                parse_flag(rest, "--out").unwrap_or_else(|| "acemusic_output.wav".into()),
            );
            let engine = AceMusicEngine::new(Some(&models_dir), EngineConfig::default())
                .expect("Failed to initialize AceMusicEngine");
            let req = GenerationRequest {
                prompt,
                instrumental: !has_switch(rest, "--with-vocals"),
                duration_seconds: duration,
                bpm,
                seed,
                streaming_first_chunk: has_switch(rest, "--streaming"),
                ..Default::default()
            };
            let mut out = engine.generate(&req).expect("Generation failed");
            prepare_generated_mix(&mut out).expect("Invalid generated audio");
            write_mix_wav_f32_atomic(&out_path, &out.pcm_interleaved_f32, out.sample_rate)
                .expect("Failed to write WAV");
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "output": out_path,
                    "durationSeconds": out.duration_seconds,
                    "seed": out.seed,
                    "metrics": out.metrics,
                }))
                .unwrap()
            );
        }
        "split-stems" => {
            let input =
                PathBuf::from(parse_flag(rest, "--in").expect("--in <audio_path> is required"));
            let out_dir =
                PathBuf::from(parse_flag(rest, "--out-dir").unwrap_or_else(|| "stems_out".into()));
            let mode_str = parse_flag(rest, "--mode").unwrap_or_else(|| "12-stem".into());
            let mode =
                StemMode::parse(&mode_str).expect("Invalid --mode (2-stem|4-stem|12-stem|16-stem)");
            ensure_roformer_stem_weights(&models_dir, true).expect("Missing stem weights");
            let (pcm, frames, sr) =
                read_audio_stereo(&input).expect("Failed to decode input audio");
            let mut sep = HierarchicalRoFormerSeparator::new(&models_dir);
            let stems = sep
                .separate(
                    &pcm,
                    frames,
                    sr,
                    mode,
                    !has_switch(rest, "--keep-silent"),
                    true,
                    None,
                    None,
                )
                .expect("Stem separation failed");
            let mut written = Vec::with_capacity(stems.len());
            for (i, s) in stems.iter().enumerate() {
                let p = out_dir.join(sanitize_stem_filename(i + 1, &s.name));
                write_stem_wav_f32_atomic(&p, &s.pcm_stereo_ch_first, frames, sr)
                    .expect("Failed to write stem WAV");
                written.push(json!({ "name": s.name, "rmsDbfs": (s.rms_dbfs * 100.0).round() / 100.0, "path": p }));
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({ "mode": mode.as_str(), "stems": written }))
                    .unwrap()
            );
        }
        "benchmark" => {
            let duration: f32 = parse_flag(rest, "--duration")
                .and_then(|s| s.parse().ok())
                .unwrap_or(12.0);
            let kernels_only = has_switch(rest, "--kernels-only");
            let out_json = parse_flag(rest, "--out").map(PathBuf::from);
            let report = benchmark::run_benchmark(&models_dir, duration, kernels_only)
                .expect("Benchmark failed");
            let formatted = serde_json::to_string_pretty(&report).unwrap();
            if let Some(p) = out_json {
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                std::fs::write(&p, format!("{formatted}\n"))
                    .expect("Failed to write benchmark JSON");
            }
            println!("{formatted}");
        }
        _ => {
            println!(
                "oxitone-acemusic-mlx — Zero-Python Native Rust + Metal/C++20 ACE-Music-V1 & Suno 12/16-Stem Engine\n\n\
                 Commands:\n  \
                   install       Register ACE Music V1 into Oxitone DAW (~/.config/oxitone/mcp-generators.json)\n  \
                   uninstall     Remove ACE Music V1 from Oxitone DAW user generators config\n  \
                   setup         Download weights & convert BS-RoFormer .ckpt -> FP16 safetensors in pure Rust\n  \
                   daemon        Run the resident HTTP & MCP JSON-RPC 2.0 daemon (default 127.0.0.1:23766)\n  \
                   mcp-stdio     Run the native MCP JSON-RPC 2.0 stdio proxy for Oxitone DAW\n  \
                   generate      Generate a 48 kHz mastered stereo WAV (--prompt, --duration, --bpm, --out)\n  \
                   split-stems   Separate any audio file into 2/4/12/16 phase-conserving stems (--in, --out-dir, --mode)\n  \
                   benchmark     Run Metal kernel microbenchmarks, 12s generation & 12/16-stem Null-Test benchmarks\n  \
                   doctor        Inspect Apple Silicon GPU, model paths, and resident daemon health"
            );
        }
    }
}
