---
title: "Quick Start"
description: "Install prerequisites, build the Rust audio engine and TypeScript SDK, and render your first deterministic WAV file."
order: 1
---

## Start with a song

On a Mac, open [Oxitone.app](/docs/en/studio/preview) and choose **Glass Harbor** to save your own copy. Click the waveform icon on the first track, then drag **Position** to change the timbre. Press ⌘S to keep editing the song as a single `.oxi` file.

With a CLI built from this checkout, you can also create a single file, unpack it to inspect the TypeScript and assets, and save a second version.

```sh
oxitone init draft.oxi
oxitone unpack draft.oxi -o ./song
oxitone pack ./song -o version-two.oxi
```

Packing and unpacking do not execute the song. Opening, previewing or exporting it runs project code. Run only projects you trust.

## Create a TypeScript folder with the CLI

On macOS with Node.js 24+ and Oxitone CLI 0.1.1 or later, choose a new or empty directory.
The bundled SDK can render the first song offline.

```sh
oxitone init my-song
cd my-song
oxitone project check .
oxitone render src/song.ts song.wav
oxitone export-midi src/song.ts song.mid
oxitone daw .
```

Edit `src/song.ts` to change the melody. Only run source entries you trust.
Run `pnpm install` or `npm install` for editor types and a project-local CLI.
If pnpm 12 reports `ERR_PNPM_IGNORED_BUILDS` for esbuild in a standalone 0.1.1
project, run `pnpm approve-builds '!esbuild'` and repeat `pnpm install`.
This keeps the install script disabled and uses the macOS binary package.

## Prerequisites for a source build

On macOS 13+, install:

- Node.js 24+ (Bun 1.3.14+ and Deno 2.9.8+ are also supported)
- pnpm 12.3.4 (matching `packageManager` in root `package.json`)
- Rust stable with `rustfmt` (plus `wasm32-unknown-unknown` if building WebAssembly)
- Xcode Command Line Tools

## Clone and Build

```sh
git clone --recurse-submodules https://github.com/backrunner/oxitone.git
cd oxitone
pnpm install --frozen-lockfile
pnpm build:native
pnpm build
pnpm example
```

`pnpm example` runs `examples/offline`. It renders a wavetable phrase, exports SMF MIDI and a portable project, re-imports the rendered WAV into a normalized sample cache, replays its slices across a tempo ramp, and verifies that saving and reloading yields identical WAV bytes. Outputs go into `target/examples/offline`.

## Render Your First Phrase

Import authoring helpers from the unified `oxitone` package:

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

To audition through an audio output device instead of rendering offline, call `const session = await project.play()` and call `await session.dispose()` when finished.

## Running with Bun and Deno

The built SDK and native addon run under Node.js 24+, Bun 1.3.14+, and Deno 2.9.8+ with identical WAV and MIDI output:

```sh
bun run --bun examples/offline/dist/index.js target/examples/bun
deno run --node-modules-dir=manual --allow-read --allow-write=target/examples/deno --allow-ffi \
  examples/offline/dist/index.js target/examples/deno
```

Pure authoring in Deno does not require `--allow-ffi`; FFI permission is only needed when compiling graphs natively or exporting audio.

## Launch the Native GPUI DAW

After installing the workspace dependencies, build the app from the repository root with a standalone Node.js 24+ distribution that includes its license.

```sh
pnpm build:daw
open target/release/Oxitone.app
```

Use ⌘N for a single file or ⇧⌘N for a directory. To launch the editor from the terminal with a TypeScript entry, use the preview build.

```sh
pnpm build:preview
pnpm install:cli
oxitone daw examples/offline/src/preview.ts
```

The window opens stopped. Press `Space` or click Play to listen. Save after editing notes, clips, or mixer controls to write the changes back to your TypeScript files.

## Related Docs

- Engine boundary and time domains: [Architecture & Concepts](/docs/en/getting-started/concepts)
- Full productions and dynamic plugin demos: [Examples](/docs/en/getting-started/examples)
- Standalone plugin distribution: [OXP & Plugin ABI](/docs/en/plugins/oxp)
