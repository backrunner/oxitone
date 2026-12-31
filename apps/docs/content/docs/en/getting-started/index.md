---
title: "Quick Start"
description: "Install prerequisites, build the Rust audio engine and TypeScript SDK, and render your first deterministic WAV file."
order: 1
---

## Start with a song

On a Mac, open [Oxitone.app](/docs/en/studio/preview). Choose **New project…** (⌘N) to keep music and code in one `.oxi` file or **New TypeScript folder…** (⇧⌘N) to work with an external editor. Keep **Four notes** selected to start with a short melody in either format.

1. Press **⌘E** to open Code. In `song.ts`, change the first `pitch: 60` to `pitch: 61`. The note moves in the piano roll.
2. Drag that note up one more semitone. The same value becomes `62`. Try changing BPM in the title bar and watch `setTempo` update.
3. Press **⌘S** to save. If the code fails to build, the last valid arrangement stays visible. Fix the error and press **⌘S** again.

Click **+ Pattern** in the arrangement. The piano roll switches to the new pattern, labeled **Unplaced**. Draw a few notes and watch the `notes` array change in Code. With the Draw tool, click bar two on the Melody track to add the pattern to the arrangement.

Press **⇧⌘E** in Code to focus the file tree. Navigate with the arrow keys and press Enter to open a file. Use **⌘P** to search paths, including files inside collapsed folders. Click **+** to add a module beside the active source file. Folder projects also pick up new modules saved in `src/` by an external editor. To explore a full arrangement, open a copy of **Glass Harbor** from the welcome window.

With the Oxitone CLI and VS Code extension installed, run **Oxitone: New Project** in a trusted workspace. Pick either format to open the DAW alongside a linked `src/song.ts` tab. Edits to this tab reach the DAW before you save.

With a CLI built from this checkout, you can also create a single file, unpack it to inspect the TypeScript and assets, and save a second version.

```sh
oxitone init draft.oxi
oxitone unpack draft.oxi -o ./song
oxitone pack ./song -o version-two.oxi
```

Packing and unpacking do not execute the song. Opening, previewing or exporting it runs project code. Run only projects you trust.

## Create a TypeScript folder with the CLI

On macOS with Node.js 24+ and the current Oxitone CLI, choose a new or empty directory.
Use `oxitone create` to choose the project format, template and tempo, or pass
a path to skip the prompts. The CLI can render offline. `oxitone render`
writes `song.wav` in the starter folder and keeps earlier takes with numbered names.

```sh
oxitone create my-song
cd my-song
oxitone project check .
oxitone render
oxitone export-midi src/song.ts song.mid
oxitone daw .
```

To start without tracks, choose **Empty** on the welcome screen before creating the file or folder. From the terminal, run `oxitone create blank --template empty` followed by `oxitone daw blank`. Choose **+ Instrument track** to place a four-beat pattern at bar 1. Draw a note in the piano roll, save and render.

Edit `src/song.ts` to change the melody. Only run source entries you trust.
Run `pnpm install` or `npm install` for editor types and a project-local CLI.
If pnpm 12 reports `ERR_PNPM_IGNORED_BUILDS` for esbuild in a standalone 0.1.1
project, run `pnpm approve-builds '!esbuild'` and repeat `pnpm install`.
This keeps the install script disabled and uses the macOS binary package.

## Prerequisites for a source build

On macOS 13+, install:

- Node.js 24+ (Bun 1.3.14+ and Deno 2.9.8+ are also supported)
- pnpm 12.31.0 (matching `packageManager` in root `package.json`)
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
