---
title: "Studio & Runtimes"
description: "Run the exact same Oxitone TypeScript project in the native macOS GPUI Studio DAW or inside browsers via WebAssembly."
order: 1
---

One declarative Oxitone project targets multiple execution and authoring surfaces without rewriting your score:

| Surface | Stack | Best for |
| --- | --- | --- |
| **[Native Preview & GPUI DAW](/docs/en/studio/preview)** | Rust + GPUI + CoreAudio + Document Service | Native macOS playlist, piano roll, mixer, plugin panels, scopes, and bidirectional `DAW <=> Code` editing |
| **[Wasm & Web Audio](/docs/en/studio/web)** | `wasm32-unknown-unknown` + Worker + SharedArrayBuffer + AudioWorklet | Browser playback, live waveform scopes, hot-reload demos, and in-memory WAV/MIDI export |
| **CLI & Headless Runtimes** | Node 24+ / Bun 1.3.14+ / Deno 2.9.8+ | Deterministic master/stem rendering, single-file ESM project builds, and CI regression suites |

## Continue Reading

- Launch the native studio: [Native Preview & GPUI DAW](/docs/en/studio/preview)
- Embed in browsers and Wasm hosts: [Wasm & Web Audio](/docs/en/studio/web)
