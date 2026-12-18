---
title: "Oxitone Documentation"
description: "Guides and reference for Oxitone: TypeScript audio authoring, Rust realtime DSP, OXP plugins, native macOS GPUI DAW, and WebAssembly."
order: 0
---

Oxitone is a TypeScript audio authoring SDK backed by a Rust realtime audio engine. You describe notes, instruments, samples, effects, bus routing, and automation in TypeScript; Rust compiles the audio graph and handles live playback, offline WAV rendering, and Standard MIDI export.

The native audio callback runs no JavaScript. In browsers, the Web Audio worklet only copies pre-rendered PCM frames from shared memory.

## Where to Start

| Task | Guide |
| --- | --- |
| Build from a checkout and render your first WAV | [Quick Start](/docs/en/getting-started) |
| Understand the TS/Rust boundary, time model, and live reload | [Architecture & Concepts](/docs/en/getting-started/concepts) |
| Run *After the Horizon*, *Midnight Circuit*, and browser demos | [Examples](/docs/en/getting-started/examples) |
| Learn unified Plugin ABI and `loadBuiltins: false` | [Plugin Architecture](/docs/en/plugins) |
| Package, verify, and resolve standalone `.oxp` plugins | [OXP & Plugin ABI](/docs/en/plugins/oxp) |
| Use native plugin panels or author `ui/panel.json` layouts | [Instrument & Effect Windows](/docs/en/plugins/plugin-ui) |
| Open Oxitone.app and share editable `.oxi` songs | [Native Preview & GPUI DAW](/docs/en/studio/preview) |
| Run the Rust engine in browsers via WebAssembly | [Wasm & Web Audio](/docs/en/studio/web) |
| Look up APIs, 40 stereo effects, and migration notes | [API Guide](/docs/en/reference/api) · [Effects](/docs/en/reference/effects) · [Migrations](/docs/en/reference/migrations) |

## Core Design Principles

**Authoring and audio execution stay separate.** TypeScript constructs editable projects and serializes versioned snapshots; Rust owns graph compilation, synthesis, decoding, mixing, and hardware I/O. Realtime audio blocks perform no heap allocations, no locking, no blocking calls, and no N-API calls.

**One plugin interface for built-ins and third parties.** All 52 first-party plugins (7 instruments, 40 stereo effects, 5 visualizers) and external Rust/C plugins share Plugin ABI. Every plugin can be distributed as a standalone `.oxp` single-file archive (`OXP1`) or directory bundle (`*.oxp/`), resolved per-project or globally through `oxitone.json`.

**Edit the same song in the DAW and in code.** On a Mac, open Oxitone.app and choose **Glass Harbor** to make an editable copy. The arrangement, piano roll, mixer and plugin panels update the TypeScript draft through the Document Service and share one undo history with the code editor. Save the song as one `.oxi` file or a TypeScript project folder.

## Platforms & Runtimes

- **Targets**: macOS 13+ is the native target (Apple Silicon primary, Intel covered in CI). The same Rust DSP core compiles to `wasm32-unknown-unknown` for browsers and Wasm runtimes.
- **JS runtimes**: Tested across Node.js 24+, Bun 1.3.14+, and Deno 2.9.8+ using the same npm entry points and native addon.
- **Synced source**: English reference pages in this site sync directly from the repository's `docs/*.md` files at build time and link back to GitHub source at the bottom of each page.
