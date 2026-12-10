---
title: "Native DAW & Runtimes"
description: "Run the same Oxitone TypeScript project in the macOS GPUI DAW, inside browsers via WebAssembly, or headlessly from the CLI."
order: 1
---

One Oxitone TypeScript project runs across desktop, browser, and headless CLI environments without rewriting your arrangement:

| Target | Stack | Use case |
| --- | --- | --- |
| **[Native Preview & GPUI DAW](/docs/en/studio/preview)** | Rust + GPUI + CoreAudio + Document Service | macOS playlist, piano roll, mixer, plugin panels, scopes, and bidirectional `DAW <=> Code` editing |
| **[Wasm & Web Audio](/docs/en/studio/web)** | `wasm32-unknown-unknown` + Worker + SharedArrayBuffer + AudioWorklet | Browser playback, live output scope, source watch, and in-memory WAV/MIDI export |
| **CLI & Headless Runtimes** | Node 24+ / Bun 1.3.14+ / Deno 2.9.8+ | Deterministic master and stem renders, single-file ESM builds, and CI checks |

## Guides in This Section

- [Native Preview & GPUI DAW](/docs/en/studio/preview)
- [Wasm & Web Audio](/docs/en/studio/web)
