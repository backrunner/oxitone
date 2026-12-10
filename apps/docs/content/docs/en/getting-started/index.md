---
title: "Quick Start"
description: "Set up your toolchain, build the Rust audio engine and TypeScript SDK, and render your first deterministic wavetable WAV."
order: 1
---

Get Oxitone building from a fresh checkout, verify deterministic offline rendering without opening speakers, and compose your first wavetable phrase.

## Prerequisites

On macOS 13+:

- **Node.js 24+** (Bun 1.3.14+ and Deno 2.9.8+ are also supported)
- **pnpm 12.3.4** (matching `packageManager` in root `package.json`)
- **Rust stable** with `rustfmt` (plus `wasm32-unknown-unknown` if building WebAssembly)
- **Xcode Command Line Tools**

## Build & Run the Offline Example

```sh
git clone https://github.com/backrunner/oxitone.git
cd oxitone
pnpm install --frozen-lockfile
pnpm build:native
pnpm build
pnpm example
```

`pnpm example` executes `examples/offline`: it synthesizes a wavetable phrase, exports SMF MIDI and a portable project, re-imports the rendered audio into a normalized sample cache, slices and replays it across a tempo ramp, and asserts byte-identical WAV output after save/reload. Artifacts are written under `target/examples/offline` with no audio hardware required.

## Author Your First Phrase

Import everything from the unified `oxitone` entry point:

```ts
import { Pattern, Project, effect, wavetable } from "oxitone";

const project = new Project({ name: "First Phrase", seed: 42 });
project.setTempo(124);

const keys = project.addChannel({
  name: "Keys",
  instrument: wavetable({
    oscA: { bank: "analog", position: 0.25, unison: 5, detune: 14 },
    filter: { type: "lowpass", cutoff: 5200 },
    amp: { attack: 0.01, decay: 0.25, sustain: 0.65, release: 0.18 },
  }),
  inserts: [effect("reverb", { decaySeconds: 1.8 }, { mix: 0.22 })],
});

project
  .addTrack("Lead")
  .use(keys)
  .add(
    new Pattern({
      lengthBeats: 4,
      notes: [
        { pitch: 60, start: 0, duration: 0.75, velocity: 0.82 },
        { pitch: 64, start: 1, duration: 0.75, velocity: 0.78 },
        { pitch: 67, start: 2, duration: 1.5, velocity: 0.85 },
      ],
    }),
  )
  .at({ bar: 1 });

await project.renderWav({ path: "phrase.wav", tailSeconds: 0.5 });
```

For live speaker playback, call `const session = await project.play()` and dispose the session when finished.

## Running on Bun & Deno

The compiled SDK and native addon run across **Node.js 24+**, **Bun 1.3.14+**, and **Deno 2.9.8+** with bitwise identical WAV and MIDI output:

```sh
bun run --bun examples/offline/dist/index.js target/examples/bun
deno run --node-modules-dir=manual --allow-read --allow-write=target/examples/deno --allow-ffi \
  examples/offline/dist/index.js target/examples/deno
```

> Pure authoring works in Deno without `--allow-ffi`. FFI permission is required only for native graph compilation and export.

## Launching the Native GPUI DAW

```sh
pnpm build:preview
pnpm install:cli
oxitone daw examples/offline/src/preview.ts
```

The window opens stopped; press `Space` or click Play to audition. Edits to notes, clips, mixer strips, and plugin panels save cleanly back to your TypeScript source.

## Next Steps

- Learn the engine invariants: [Architecture & Core Concepts](/docs/en/getting-started/concepts)
- Run the 43-track melodic dubstep & dynamic plugin demos: [Flagship Examples](/docs/en/getting-started/examples)
- Package standalone plugins: [OXP 1.0 & ABI v3](/docs/en/plugins/oxp)
