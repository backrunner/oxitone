---
title: "Examples"
description: "Four runnable workspace projects covering 50-track production, dynamic Rust/C plugins, offline rendering, and browser Wasm playback."
order: 3
---

To explore the native workspace, open [Oxitone.app](/docs/en/studio/preview) and choose **Glass Harbor** to save an editable `.oxi` copy. The 24-bar, eight-track song uses only built-in instruments and effects.

The `examples/` directory provides four more projects ranging from a minimal offline render to a 50-track mix and a browser player. They double as reference code and regression fixtures.

## 1. After the Horizon (50-Track Production)

A complete 3-minute, 112-bar melodic dubstep arrangement with 50 tracks, 25 buses, layered wavetable synths, a CC BY 4.0 two-microphone grand piano, public-domain strings, guitar, and drumkit recordings, plus the Circuit drum plugin.

```sh
# Prepare verified soundpacks and the song's standalone plugins
pnpm example:horizon:prepare

# Render full master WAV and MIDI into target/examples/after-the-horizon
pnpm example:horizon

# Open in the native macOS GPUI DAW
pnpm daw examples/after-the-horizon/src/song.ts
```

### Check the master

The default render writes one stereo WAV. For programmatic rendering, `renderWav` defaults to `stems: "none"`. Check `report.json` for integrated loudness, true peak and the dynamics of each section. To isolate mixer buses in seven excerpts, run the optional `pnpm example:horizon:stems` command.

Preparation builds and pins the standalone `.oxp` packages used by this project. The native render runs with `loadBuiltins: false` and checks plugin formats and fault counts. Repeat the preparation step when adding a new plugin.

## 2. Midnight Circuit (Dynamic Rust & C Plugins)

A 16-bar track that builds a local Rust drum-machine library and a C gain effect, demonstrating Plugin ABI parameters, automation, bus sends, and sidechain compression without external samples:

```sh
pnpm example:drums
pnpm preview examples/drum-machine/src/preview/song.ts
pnpm preview examples/drum-machine/src/preview/mixer.ts
```

Outputs are written to `target/examples/drum-machine`.

## 3. Offline (Portable Save & Slicer Tempo Ramp)

Demonstrates portable project persistence, normalized sample caches, slicer tempo-sync repitching, and byte-exact reload checks:

```sh
pnpm example
```

## 4. Web (Browser Wasm + AudioWorklet)

Runs the same Rust DSP engine inside a browser Worker + SharedArrayBuffer + AudioWorklet with a live scope, source watch, and WAV download:

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

After preparing *After the Horizon*, run `pnpm example:horizon:wasm` to verify its full Wasm render under `target/examples/wasm`.
