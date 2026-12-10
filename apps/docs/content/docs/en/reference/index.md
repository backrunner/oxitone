---
title: "Reference"
description: "Package and Rust crate layout for Oxitone, plus links to the API guide, 40 stereo effects, and migration notes."
order: 1
---

This section summarizes Oxitone's TypeScript packages and Rust crates, along with links to detailed API, effects, and migration documentation.

## TypeScript Packages

| Package | Purpose |
| --- | --- |
| `oxitone` | Unified native authoring entry re-exporting builders, presets, sample import, native facade, and `oxitone/oxp` |
| `@oxitone/core` | `Project`, patterns, tracks, instrument/plugin helpers, automation lanes, and portable project persistence |
| `@oxitone/oxp` | OXP 1.0 packaging SDK (`OXP1` solid and directory bundles), verifier, typegen, and `oxitone.json` resolver |
| `@oxitone/samples` | `importSample` metadata inspection and normalized WAV sample caching |
| `@oxitone/soundpacks` | 81 open-licensed (CC0 / CC-BY) multi-sampled instrument presets and 9 sampled drum kits |
| `@oxitone/midi` | Standard MIDI File (SMF) export facade and report types |
| `@oxitone/protocol` | Versioned wire schemas, canonical serialization, and `OxitoneError` codes |
| `@oxitone/native` | Lower-level native engine facade, `.oxp` registration, and host binary resolver |
| `@oxitone/web` | Browser and Wasm entry (`WasmEngine`, `WebAudioSession`, `oxitone.wasm`, `oxitone-lite.wasm`) |
| `@oxitone/cli` | `oxp`, `daw`, `preview`, `build`, `inspect`, `render`, `export-midi`, `soundpacks`, and `doctor` CLI |

## Key Rust Crates

- **`crates/oxitone`**: Pure-Rust engine host crate for native Rust applications.
- **`crates/plugin` (`oxitone-plugin`)**: Zero-dependency Plugin ABI 1.0 SDK for third-party and built-in DSP plugins.
- **`crates/oxp` (`oxitone-oxp`)**: Native `OXP1` solid archive and `*.oxp/` directory bundle packager and verifier.
- **`crates/oxp-builtin`**: Standalone ABI 1.0 `.oxp` wrapper compiling each of the 52 built-ins individually.
- **`crates/engine` / `crates/dsp` / `crates/graph` / `crates/render`**: Realtime graph compilation, synthesis, effects DSP, mixing, and offline rendering.

## In This Section

- [Authoring & Native API Guide](/docs/en/reference/api)
- [40 Built-in Electronic Effects](/docs/en/reference/effects)
- [Compatibility & Migration Notes](/docs/en/reference/migrations)
