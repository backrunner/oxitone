---
title: "Welcome to Oxitone"
description: "Oxitone audio handbook: declarative TypeScript authoring, Rust realtime DSP, OXP 1.0 plugin packaging, native GPUI DAW, and WebAssembly."
order: 0
---

**Oxitone** is a **TypeScript authoring SDK** backed by a **Rust realtime audio engine**. Write notes, wavetable synths, multi-sampled instruments, effects, and automation in clean TypeScript; Rust compiles the audio graph and owns live CoreAudio playback, offline WAV rendering, and MIDI export.

The native audio callback **never runs JavaScript**; in browsers, the Web Audio worklet only copies pre-rendered PCM from shared memory.

## Start Here

| What you want to do | Recommended guide |
| --- | --- |
| Build from source and render your first wavetable phrase | [Quick Start](/docs/en/getting-started) |
| Understand the TS authoring vs. Rust realtime boundary | [Architecture & Concepts](/docs/en/getting-started/concepts) |
| Render *After the Horizon* and *Midnight Circuit* | [Flagship Examples](/docs/en/getting-started/examples) |
| Learn unified Plugin ABI v3 across all 52 built-ins | [Plugin Architecture](/docs/en/plugins) |
| Package & distribute standalone `.oxp` plugins cross-arch | [OXP 1.0 & ABI v3](/docs/en/plugins/oxp) |
| Customize native GPUI panels (`ui/panel.json`) | [Instrument & Effect Windows](/docs/en/plugins/plugin-ui) |
| Launch the source-backed macOS GPUI DAW (`DAW <=> Code`) | [Native Preview & GPUI DAW](/docs/en/studio/preview) |
| Run the exact same Rust DSP in browsers via Wasm | [Wasm & Web Audio](/docs/en/studio/web) |
| Look up APIs, 40 stereo effects, and migration notes | [API Guide](/docs/en/reference/api) · [Effects](/docs/en/reference/effects) · [Migrations](/docs/en/reference/migrations) |

## Three Core Invariants

**Strict authoring-to-realtime separation.** TypeScript produces versioned, canonical snapshots and edit transactions; Rust owns graph compilation, scheduling, synthesis, decoding, mixing, and hardware I/O. Realtime audio blocks are allocation-free, lock-free, non-blocking, and free of N-API calls.

**Unified Plugin ABI v3 & OXP 1.0.** All 52 first-party plugins (7 instruments, 40 stereo effects, 5 DAW visualizers) and third-party Rust/C plugins share one C ABI v3 contract. Every plugin can be packaged as a standalone solid `OXP1` archive or isomorphic `*.oxp/` directory bundle and resolved per-project or globally through `oxitone.json`.

**Source-backed bidirectional DAW (`DAW <=> Code`).** `oxitone daw` launches a native macOS GPUI studio directly against your TypeScript entry. Piano roll, playlist, mixer, automation, and plugin panel gestures write clean atomic transactions back to your TypeScript source with journaled Undo/Redo.

## Platform & Runtime Support

- **Native target**: macOS 13+ (Apple Silicon primary, Intel covered in CI); the shared Rust engine also targets `wasm32-unknown-unknown` for browsers and Wasm runtimes.
- **JavaScript runtimes**: Tested across **Node.js 24+**, **Bun 1.3.14+**, and **Deno 2.9.8+** using the exact same npm entry points and native addon.
- **Synced documentation**: English reference pages in this handbook sync directly from the repository's canonical `docs/*.md` files on every build, linked to GitHub source at the bottom of each page.
