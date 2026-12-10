---
title: "Flagship Examples"
description: "Explore Oxitone's four built-in reference projects: After the Horizon (43-track production), Midnight Circuit (dynamic plugins), Offline, and Web."
order: 3
---

The `examples/` workspace includes four end-to-end productions spanning offline rendering, native Rust/C plugins, a full 43-track mix, and browser WebAssembly playback.

## 1. After the Horizon (43-Track Melodic Dubstep)

*After the Horizon* is a 3-minute, 112-bar production featuring **43 tracks, 24 buses**, layered wavetable synths, a CC BY 4.0 two-microphone grand piano, public-domain strings, guitar, and drumkit recordings, plus the Circuit drum plugin.

```sh
# Fetch verified soundpacks and build the local drum plugin
pnpm example:horizon:prepare

# Render full master WAV & MIDI into target/examples/after-the-horizon
pnpm example:horizon

# Export individual stems
pnpm example:horizon:stems

# Open interactively in the native GPUI DAW
pnpm daw examples/after-the-horizon/src/song.ts
```

### Pure `.oxp` Decoupled Execution (`loadBuiltins: false`)

*After the Horizon* also serves as the end-to-end bitwise parity benchmark for OXP 1.0: build all 54 standalone `.oxp` packages and run the production purely through `.oxp` plugins with compiled-in built-ins disabled:

```sh
pnpm build:oxp --all
pnpm example:horizon
```

Both built-in execution and pure `.oxp` execution (`loadBuiltins: false`) produce **bitwise identical SHA-256 WAV masters**.

## 2. Midnight Circuit (Dynamic Rust & C Plugins)

*Midnight Circuit* is a 16-bar arrangement that compiles a local Rust drum-machine library and a C gain effect, verifying ABI v3 parameter/automation paths, bus sends, and sidechain compression without external sample downloads:

```sh
pnpm example:drums
pnpm preview examples/drum-machine/src/preview/song.ts
pnpm preview examples/drum-machine/src/preview/mixer.ts
```

Outputs are written under `target/examples/drum-machine`.

## 3. Offline (Portable Save & Slicer Tempo Ramp)

Demonstrates portable project persistence, normalized sample caches, slicer tempo-sync repitching, and byte-exact reload verification:

```sh
pnpm example
```

## 4. Web (Browser Wasm + AudioWorklet)

Runs the exact same Rust DSP engine inside a browser Worker + SharedArrayBuffer + AudioWorklet with live waveform scopes, watch reload, and WAV export:

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

After preparing *After the Horizon*, you can also run `pnpm example:horizon:wasm` to render and compare its full Wasm output under `target/examples/wasm`.
