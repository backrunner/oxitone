---
title: "Examples"
description: "Four runnable workspace projects covering 43-track production, dynamic Rust/C plugins, offline rendering, and browser Wasm playback."
order: 3
---

The `examples/` directory provides four complete projects ranging from a minimal offline render to a 43-track mix and a browser player. They double as reference code and regression fixtures.

## 1. After the Horizon (43-Track Production)

A complete 3-minute, 112-bar melodic dubstep arrangement with 43 tracks, 24 buses, layered wavetable synths, a CC BY 4.0 two-microphone grand piano, public-domain strings, guitar, and drumkit recordings, plus the Circuit drum plugin.

```sh
# Download verified soundpacks and build the local drum plugin
pnpm example:horizon:prepare

# Render full master WAV and MIDI into target/examples/after-the-horizon
pnpm example:horizon

# Export individual stems
pnpm example:horizon:stems

# Open in the native macOS GPUI DAW
pnpm daw examples/after-the-horizon/src/song.ts
```

### Pure `.oxp` Parity Check (`loadBuiltins: false`)

*After the Horizon* also verifies decoupled OXP 1.0 execution. Build all 54 standalone `.oxp` packages, then run the project with compiled-in built-ins disabled (`loadBuiltins: false`):

```sh
pnpm build:oxp --all
pnpm example:horizon
```

Both compiled-in execution and pure `.oxp` execution produce bitwise identical SHA-256 WAV masters.

## 2. Midnight Circuit (Dynamic Rust & C Plugins)

A 16-bar track that builds a local Rust drum-machine library and a C gain effect, demonstrating ABI 1.0 parameters, automation, bus sends, and sidechain compression without external samples:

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
