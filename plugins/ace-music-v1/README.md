# `@oxitone/plugin-ace-music-v1` — Native Rust + Metal/C++20 ACE Music V1 & Suno 12/16-Stem DAW Plugin

Zero-Python AI music generation and Suno-grade 2/4/12/16-stem track separation plugin for **Oxitone DAW** (`oxitone daw`), powered natively on macOS Apple Silicon (`arm64`) by:

- **`vendor/acemusic-mlx` (Rust + C++20/Metal `libmlx`)**: Shared native **ACE-Music-V1-Flash** engine (Looped Qwen3.5-2B + 8-bit DSpark speculative drafter + 2B Flow-Matching DiT + 48 kHz Spectral Audio Decoder + ITU-R BS.1770-4 mastering).
- **`crates/acemusic-mlx` (`oxitone-acemusic-mlx`, 100% Pure Rust + Embedded Metal Shaders)**: Native two-stage BS-RoFormer 2/4/12/16-stem separator, zero-PyTorch `.ckpt -> .safetensors` head-pruning converter, parallel model downloader, and unified single-process resident HTTP/MCP GPU daemon (`127.0.0.1:23766`).

## Architectural Boundaries

- **Zero Python Runtime or Build Venv**: Both song generation and 12/16-stem BS-RoFormer separation execute inside a single native Rust process (`oxitone-acemusic-mlx`) with direct in-memory 48 kHz stereo PCM handoff when `autoSplitStems` is enabled.
- **DAW-Only Authoring Plugin**: Integrates strictly through Oxitone's MCP/Generator layer (`~/.config/oxitone/mcp-generators.json` or `oxitone-generators.json`) without touching any realtime CoreAudio DSP callback.
- **100% Pure WAV Project Output**: Every committed generation or stem split freezes content-addressed WAV files into `<projectRoot>/assets/samples/<sha256>.wav` and writes deterministic `project.importGenerated(...)` calls into `song.ts`.

## Pure-Rust Apple Silicon Metal Operators (`crates/acemusic-mlx/src/shaders/`)

- **`oxi_stft_2048`, `oxi_irfft_2048`, `oxi_istft_overlap_add_2048`, `oxi_polyphase_resample_1d`**: 2048-point in-threadgroup Radix-2 Cooley-Tukey GPU STFT/iSTFT, COLA squared-Hann synthesis, and a 256-tap Kaiser prototype with a longer kernel for downsampling. The converter uses the exact ratio between the source and 44.1 kHz. Only the coefficient table is bounded to 512 phases plus one interpolation endpoint.
- **`oxi_csr_band_rmsnorm_fp16` & `oxi_csr_band_mma_gemm`**: Packs all 62 irregular BS-RoFormer frequency bands into two `metal::simdgroup_half8x8` launches with zero runtime shader recompilation across audio chunk lengths.
- **`oxi_flash_rope_gated_attn_d64` & `oxi_batched_gemm_f16`**: Single-command-buffer Axial Time/Frequency Transformer execution fusing interleaved RoPE, online-softmax `D=64` FlashAttention-2, sigmoid attention gating, high-occupancy `32×64` `simdgroup_half8x8` GEMMs, and width-grouped `Tanh + GLU` MaskEstimator heads.
- **`oxi_complex_wiener_apportion`**: Complex Wiener sub-stem apportionment. With residual preservation enabled, the separator computes the residual against the delivered stems at the original sample rate and frame count. Accumulation uses float64 and the final WAV files store float32 samples, so reconstruction is subject to floating-point rounding.

Oxitone saves generated mixes and stems as stereo float32 WAV. The model uses mixed precision, including half-precision kernels.

Generated mixes use a 48 kHz clock. Mastering targets −16 LUFS by default. After the sample limiter, Oxitone checks both the mixer and delivery filters at 4×. If either estimated peak exceeds −1 dBTP, Oxitone reduces the gain of both channels equally. This can leave the final loudness below target. The automatic separator receives the same samples as the saved mix. The WAV writer preserves levels, including the relative levels of individual stems.

## Quick Start

```sh
# 1. Build native binary, download weights & convert pruned FP16 RoFormer safetensors (pure Rust)
node plugins/ace-music-v1/bin/oxitone-ace-music.mjs setup

# 2. Register plugin into Oxitone DAW (~/.config/oxitone/mcp-generators.json)
node plugins/ace-music-v1/bin/oxitone-ace-music.mjs install

# 3. Inspect health or run Apple Silicon Metal & 12/16-stem Null-Test benchmarks
node plugins/ace-music-v1/bin/oxitone-ace-music.mjs doctor
node plugins/ace-music-v1/bin/oxitone-ace-music.mjs benchmark
```

## Measured Apple M5 Max (64 GB Unified Memory) Benchmarks

- **12.0 s 48 kHz Stereo Song Generation (`ACE-Music-V1-Flash` Native C++20/Metal)**: **`2.803 s` (`4.28×` RT)** — Plan `311.8 tok/s`, Music `312.2 tok/s`, 16-NFE DiT `0.915 s`, 48 kHz Spectral Decoder `0.283 s`.
- **12-Stem Suno Separation (Pure Rust + Metal)**: **`3.408 s` (`3.52×` RT)** — **`162.65 dB`** Mix Conservation Null-Test SNR (`2.98e-8` max error).
- **16-Stem (+Drum Kit) Separation (Pure Rust + Metal)**: **`4.115 s` (`2.92×` RT)** — **`162.71 dB`** Mix Conservation Null-Test SNR (`2.98e-8` max error).
