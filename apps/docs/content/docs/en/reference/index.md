---
title: "Reference Overview"
description: "Package and Rust crate map for Oxitone alongside entry points for the API guide, 40 stereo effects, and migration notes."
order: 1
---

This section indexes Oxitone's TypeScript packages, Rust crates, built-in instruments and effects, and compatibility notes.

## TypeScript Packages

| Package | Responsibility |
| --- | --- |
| `oxitone` | Unified native authoring entry re-exporting builders, presets, sample import, native facade, and `oxitone/oxp` |
| `@oxitone/core` | `Project`, patterns, tracks, instrument/plugin helpers, automation lanes, and portable project files |
| `@oxitone/oxp` | OXP 1.0 packaging SDK (`OXP1` solid & directory bundles), verifier, typegen, and `oxitone.json` resolver |
| `@oxitone/samples` | `importSample` metadata inspection and normalized WAV sample caching |
| `@oxitone/soundpacks` | 81 open-licensed (CC0 / CC-BY) multi-sampled instrument presets and 9 sampled drum kits |
| `@oxitone/midi` | Standard MIDI File (SMF) export facade and report contracts |
| `@oxitone/protocol` | Versioned wire schemas, canonical serialization, and `OxitoneError` codes |
| `@oxitone/native` | Lower-level native engine facade, `.oxp` registration, and host binary resolver |
| `@oxitone/web` | Browser & Wasm entry (`WasmEngine`, `WebAudioSession`, `oxitone.wasm`, `oxitone-lite.wasm`) |
| `@oxitone/cli` | `oxp`, `daw`, `preview`, `build`, `inspect`, `render`, `export-midi`, `soundpacks`, and `doctor` CLI |

## Key Rust Crates

- **`crates/oxitone`**: Pure-Rust engine host crate for native Rust applications.
- **`crates/plugin` (`oxitone-plugin`)**: Zero-dependency Plugin ABI v3 SDK for third-party and first-party DSP plugins.
- **`crates/oxp` (`oxitone-oxp`)**: Native `OXP1` solid archive & `*.oxp/` directory bundle packager and verifier.
- **`crates/oxp-builtin`**: Standalone ABI v3 `.oxp` wrapper compiling each of the 52 built-in plugins individually.
- **`crates/engine` / `crates/dsp` / `crates/graph` / `crates/render`**: Realtime graph compilation, synthesis, effects DSP, mixing, and offline rendering.

## Guides in This Section

- [Authoring & Native API Guide](/docs/en/reference/api)
- [40 Built-in Electronic Effects](/docs/en/reference/effects)
- [Compatibility & Migration Notes](/docs/en/reference/migrations)
