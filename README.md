<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/oxitone-logo-dark.svg">
    <img src="assets/brand/oxitone-logo-light.svg" alt="Oxitone" width="360" height="96">
  </picture>
</p>

<p align="center"><strong>Code your sound.</strong> A TypeScript authoring SDK backed by a Rust realtime audio engine.</p>

<p align="center">
  <a href="https://github.com/backrunner/oxitone/actions/workflows/macos.yml"><img src="https://github.com/backrunner/oxitone/actions/workflows/macos.yml/badge.svg" alt="macOS CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-7f52ff.svg" alt="MPL-2.0 license"></a>
</p>

Oxitone is a TypeScript authoring SDK with a Rust audio engine. Write notes,
instruments, samples, effects and automation in TypeScript; Rust compiles the graph
and handles playback, WAV rendering and MIDI export. The native callback runs no
JavaScript; the Web Audio worklet only copies pre-rendered PCM from shared memory.

macOS 13+ is the target platform. Apple Silicon is the primary development target;
the macOS CI matrix also builds and tests Intel. The shared Rust engine also runs
in Wasm runtimes and browsers through `@oxitone/web`.

## Start a song

On macOS with Node.js 24 or later, install the CLI from npm. You can also
use `brew install backrunner/tap/oxitone` or build from this checkout with
`pnpm install:cli`.

```sh
npm install -g @oxitone/cli
```

Run `oxitone create` to choose a folder or a single `.oxi` file, start with four
editable notes or an empty arrangement, and set the tempo. For a repeatable
setup, pass a path directly. The CLI includes the SDK for offline rendering.

```sh
oxitone create my-song --bpm 120
cd my-song
oxitone project check .
oxitone render
oxitone export-midi src/song.ts song.mid
oxitone daw .
```

A bare `oxitone render` writes `song.wav` in this folder. Later takes use
`song-2.wav`, `song-3.wav`, and so on. No WebAssembly or player bundle is built.
Run `oxitone init` to initialize the current empty directory without prompts.

To work with a single editable file, run `oxitone init my-song.oxi`, then
`oxitone daw my-song.oxi`. Both formats run TypeScript. Open only projects you trust.

In either format, press **⌘E** to open Code beside the piano roll. Change the first
pitch in `src/song.ts` from `60` to `61` and watch the note move. Drag it up one
semitone in the piano roll and the same value becomes `62`. Press **⌘S** to save.
Press **⇧⌘E** in Code to focus the file tree or **⌘P** to find a file by path.
Use **+** to create a TypeScript module beside the current source file.

To start with no notes, select **Empty** on the welcome screen before creating
a project. From the terminal, run `oxitone create blank --template empty` and
`oxitone daw blank`. Choose **+ Instrument track** and draw a note in the piano
roll. The arrangement already contains the pattern at bar 1.

In a folder project, saving files in an external editor also refreshes the DAW.
For live edits before saving, use the [VS Code extension](packages/editor-vscode/README.md).
Its **Oxitone: New Project** command opens the DAW and the linked `src/song.ts` together.
For editor types and project-local scripts, run `pnpm install` or `npm install` in the new project.
If pnpm 12 reports `ERR_PNPM_IGNORED_BUILDS` for esbuild in a standalone project
created by 0.1.1, run `pnpm approve-builds '!esbuild'` and repeat `pnpm install`.
This keeps the install script disabled and uses the macOS binary package.

## Run from a checkout

Install Node.js 24+, Rust with `rustfmt`, Xcode Command Line Tools and the pnpm
version specified by `packageManager` in [package.json](package.json).
Cargo resolves the ACE Music path dependencies even for builds that skip the generator.

```sh
git submodule update --init --recursive
pnpm install --frozen-lockfile
pnpm build
pnpm example
```

The [offline example](examples/offline) creates a synth phrase, MIDI file and
portable project, imports the rendered phrase into a normalized sample cache, then
plays its slices through a tempo ramp. It verifies that saving and restoring the
sample project produces identical WAV bytes. Files go into `target/examples/offline`.
It does not need an audio device.

The built SDK and CLI run on **Node.js 24+, Bun 1.3.14+ and Deno 2.9.8+**. All
three use the same npm entry points and the same Rust addon for the host architecture.
These commands run the built offline example and give each runtime its own output directory.

```sh
bun run --bun examples/offline/dist/index.js target/examples/bun
deno run --node-modules-dir=manual --allow-read --allow-write=target/examples/deno --allow-ffi \
  examples/offline/dist/index.js target/examples/deno
```

Deno uses the local `node_modules` installed by pnpm. Pure authoring works without
FFI permission. Native compilation and export require `--allow-ffi`. The same
runtime can also launch the [CLI and its project workers](docs/preview.md).

`pnpm example:horizon:prepare && pnpm example:horizon` prepares and renders the
flagship example [After the Horizon](examples/after-the-horizon): a 3-minute, 120-bar
melodic dubstep production with 44 tracks, 25 buses, layered native synths, a CC BY 4.0
two-microphone grand piano, public-domain strings/guitar/drumkit recordings, and the Circuit
drum plugin. Outputs go into
`target/examples/after-the-horizon`.

`pnpm example:drums` builds a local Rust drum-machine dynamic library and a C gain
effect, verifies their native parameter/automation paths, and renders
[Midnight Circuit](examples/drum-machine): a 16-bar song with drums, bass, chords and
melody. WAV, drum solo, MIDI, portable project and verification report go into
`target/examples/drum-machine`. No external samples are needed.

The unified entry point is `oxitone`; the individual workspace packages remain available:

```ts
import { Pattern, Project, wavetable } from "oxitone";

const project = new Project({ seed: 42 });
const keys = project.addChannel({
  instrument: wavetable({
    oscA: { wave: "triangle" },
    amp: { release: 0.1 },
  }),
});
project
  .addTrack("Keys")
  .use(keys)
  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))
  .at({ bar: 1 });
await project.renderWav({ path: "phrase.wav", tailSeconds: 0.2 });
```

For device playback, use `const session = await project.play()` and dispose the
session when finished. [The API guide](docs/api.md) covers transport, samples,
automation, persistence and the lower-level native facade.

For pure-Rust hosts and plugin authors (keeping declarative authoring in TypeScript),
the workspace also provides the **`oxitone`** Engine Host crate (`crates/oxitone`), the
zero-dependency **`oxitone-plugin`** Plugin ABI SDK crate (`crates/plugin`), and the
**`oxitone-oxp`** / **`@oxitone/oxp`** (`oxitone/oxp`, `oxitone oxp ...`) OXP packaging SDK
supporting standalone single-plugin `.oxp` archives (custom `OXP1` binary or isomorphic directory
bundle), cross-architecture targets, and Node.js-style project-local + global plugin resolution via
`oxitone.json`. See [the OXP & Plugin ABI guide](docs/oxp.md),
[the OXP specification](.agents/docs/27-oxp-plugin-standard.md), and
[the API guide](docs/api.md#pure-rust-engine-host-and-plugin-sdk).

## Multi-sampled instruments, hybrid wavetables and additive synthesis

- **81 soundpack presets (`oxitone/soundpacks` / `@oxitone/soundpacks`)**: `CC0-1.0`, `Unlicense`, `CC-BY-3.0` and
  `CC-BY-4.0` multi-sampled pianos (`steinway-grand`, `salamander-grand`, `pop-grand`, `concert-hall-grand`,
  `kawai-grand`, `cp80-electric-grand`, `rhodes-stage`, `wurlitzer-ep200`, `pianet-t`, `tx81z-piano`,
  `living-room-upright`, `studio-upright`, `una-corda-soft`, `felt-piano`, `vintage-upright`, `fm-electric-piano`),
  guitars (`classical`, `clean`, `jazz`, `overdrive`, `distortion`, `steel`), basses (`finger`, `picked`, `lately`,
  `jazz`, `growl`, `electric-upright`, contrabass), plucked (`concert-harp`, `ukulele`, `kalimba`, `dan-tranh`),
  keys (`pipe-organ`, `harpsichord`, `accordion`, `clavinet`, `celesta`), solo & section strings, woodwinds (full
  soprano/alto/tenor/baritone saxophone family + `harmonica`), brass, mallets (`vibraphone`, `marimba`,
  `xylophone`, `glockenspiel`, `handpan`, `balafon`, `wine-glasses`), pitched percussion (`timpani`, `tubular-bells`),
  vintage synths (`analog-brass`, `string-machine`, `synth-choir`, `sweep-pad` via `synth()`), and **9 sampled drum kits**
  powered by the native `oxitone.drumkit@1.0.0` instrument (`studio-jazz-kit`, `lofi-acoustic-kit`,
  `vintage-rock-kit`, `modern-rock-kit`, `brush-indie-kit`, `analog-808-kit`, `synth-electro-kit`,
  `world-percussion-kit`, `modern-edm-kit` via `drumKit()` / `addDrumChannel()`).
- **170 wavetable presets** across [nine packages](examples/offline/docs/GENRE-BANK.md). Choose a package with
  `const house = selectWavetablePresetPackage("nightBus")`, browse `house.list({ role: "sub" })` and
  load `house.channel("clubWeight")` for the full rack. Eight genre packages have four macros per sound.
  Try the [club collection](examples/offline/docs/CLUB-BANK.md) for two Dubstep banks, Progressive House,
  Future House and brighter Future Bass chords.
  The engine supports three oscillators, 28 morphing banks, custom cycles, two voice filters, primary bypass,
  wide unison, beat-synced curves and up to 4× oversampling. See the [offline comparison](examples/offline/docs/VITAL-AB.md).
- [Five performance patches](examples/offline/docs/PERFORMANCE.md) use audio-to-table extraction, granular and
  spectral layers, two phase warps, independent stereo buses, pressure and slide, macro-linked inserts and an
  arpeggiator. Exchange patches as Oxitone presets and use your own source PCM.
- **Native 64-partial Additive Synthesizer (`oxitone.additive@1.0.0`)**: `additive(options?)` and 12 curated
  `additivePreset()` instruments (drawbar & pipe organs, choir formant pads, tubular bells, marimba, electric piano).
- **Native White & Multi-color Noise Generator (`oxitone.noise@1.0.0`)**: `whiteNoise(options?)` / `noise(options?)`
  support white, pink, brown, blue, violet and crackle. The [14 noise presets](examples/offline/docs/NOISE.md)
  include slowly drifting atmospheres and beat-synced EDM rises, downlifters and reverse swells.
  Use `noisePreset("edmWhiteRiser", { sweep: { beats: 8 } })` for a two-bar rise in 4/4.

```sh
node packages/cli/dist/index.js soundpacks install felt-piano classical-guitar vibraphone studio-jazz-kit
node packages/cli/dist/index.js soundpacks verify all
```

See [the soundpacks package README](packages/soundpacks/README.md) for the complete instrument
catalog and authoring examples. Audio binaries are downloaded on demand and verified by SHA-256
into `~/.cache/oxitone/soundpacks`; no sample binaries are committed to the repository.

## Native preview and DAW

Oxitone includes a native macOS DAW built with GPUI and the same Rust audio engine.
Explore your TypeScript project as a playlist, piano roll and mixer, with instrument
and effect panels, source automation, a pattern browser and live audio scopes.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/preview-dark.png">
    <img src="assets/screenshots/preview-light.png" alt="Glass Harbor playing in Oxitone, with eight arrangement tracks above the piano roll and mixer" width="1440">
</picture>

_Glass Harbor in the native DAW. [Screenshot details](assets/screenshots/README.md)._

### Build the standalone Mac app

```sh
pnpm build:daw
open target/release/Oxitone.app
```

Choose **Glass Harbor** for an editable demo. Click a track's instrument icon to open its
panel, or click the FX count in the mixer to explore its effects. Use ⌘N for a single
`.oxi` file, ⇧⌘N for a TypeScript folder, and ⌘O to open either. The app includes its
own runtime. The local build is ad-hoc signed for the build architecture and has no
Developer ID signature or notarization.
Use `pnpm build:daw --zip` to also create a verified `Oxitone-macos-<arch>.zip` next to the app.

After building, run `pnpm demo:daw` on a Mac with screen capture permission. It saves
`target/daw-review/release/Glass Harbor Demo.zip` with the song, a second `.oxi` with five
meters on Master, a WAV, the MIDI tracks and 13 native screenshots. Both projects must
produce identical WAV and MIDI files. The capture session uses a simulated audio sink.
Run `pnpm gallery:daw` for a searchable [offline gallery](assets/screenshots/README.md#device-gallery)
of all 52 built-in devices. Each entry pairs full-width dark and compact light views
with the editable `.oxi` used in both captures.

### Share an editable project

```sh
oxitone pack ./my-song -o sketch.oxi
oxitone unpack sketch.oxi -o ./restored-song
oxitone render sketch.oxi sketch.wav
oxitone export-midi sketch.oxi sketch.mid
```

An `.oxi` holds compressed TypeScript sources and project assets. Pack and unpack
require a new destination and do not execute the song. Review the project folder before
sharing. Installed dependencies, global plugins and external samples travel separately.
See [single-file projects](docs/preview.md#single-file-projects) for limits and saving.

### Run a viewer from the CLI

```sh
pnpm build:preview
pnpm example:horizon:prepare
pnpm daw examples/after-the-horizon/src/song.ts
pnpm preview examples/offline/src/preview.ts
# The bundled drum-machine arrangement, after pnpm example:drums:
pnpm preview examples/drum-machine/src/preview/song.ts
```

`preview` opens a read-only view with play, pause, seek and loop controls. For directory and file entries, watch is
on by default. Imported source changes rebuild the project and swap the native
graph during playback. Code or compile errors retain the last valid project and
appear as diagnostics. The app starts stopped; press Space or Play to listen.

Open the same app in editable DAW mode:

```sh
node packages/cli/dist/index.js daw examples/offline/src/preview.ts
# Or install the checkout's CLI, then use it from your shell:
pnpm install:cli
oxitone daw examples/offline/src/preview.ts
```

DAW mode edits notes, clip placement, mixer settings, tempo, plugin instances and
automation through the Document Service. Edits update the TypeScript draft;
Save writes the source files, and Undo/Redo share the same project history. The
[VS Code extension](packages/editor-vscode/README.md) connects code tabs to that
same session, including unsaved edits and conflict review.

Export a Project or a sync/async factory from your entry file. `--no-watch` loads
once. `--watch-path path` adds file dependencies read at runtime. `pnpm build:preview`
creates the separate unsigned CLI viewer. See [the preview guide](docs/preview.md) for
entry examples, editing scopes, transport controls, plugin registration and current limits.

## Browser preview

For Wasm and Web Audio, see [the web guide](docs/web.md):

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

Open the displayed localhost URL and press Play. The browser demo includes synths,
the same drum machine, effects, seek/pause, a live output scope, WAV download and
source watch. Edit `examples/web/src/song.ts`; invalid updates retain the last good
song. After `pnpm example:horizon:prepare && pnpm example:horizon`, the three-minute
melodic dubstep demo is available in the browser; `pnpm example:horizon:wasm`
renders and compares its complete Wasm output under `target/examples/wasm`.

## Development checks

Run the Wasm build after the workspace build. The web package build replaces
`packages/web/dist`, and the tests load both the full and lite engines from there.

```sh
pnpm build
pnpm build:wasm
pnpm format:check
pnpm lint
pnpm typecheck
cargo build -p oxitone-preview
pnpm test
pnpm test:runtimes
cargo fmt --all --check
cargo test --workspace
cargo bench -p oxitone-bench --bench slicer_tempo
cargo bench -p oxitone-bench --bench preview
```

`pnpm build`, lint and typecheck include the executable examples. `pnpm schemas`
regenerates protocol schemas; generated native bindings are produced by the native
build and must not be edited manually.

[macOS CI](.github/workflows/macos.yml) installs locked dependencies, builds from
source, checks schema drift, runs all tests, examples and focused benchmarks on
both architectures. Native tests use simulated sinks; browser tests require a
no-device audio sink and fail if it is unavailable. Tests never open system audio
outputs or change the selected device. These checks do not establish physical-device
or long-term latency acceptance. See [CI details](docs/ci.md).

[Migration notes](docs/migrations.md), [architecture](.agents/docs/01-architecture.md)
and [remaining milestones](.agents/docs/10-implementation-status.md) describe the
current contracts and release gaps. Contributions follow [AGENTS.md](AGENTS.md).

Oxitone is free and open source software licensed under the [Mozilla Public License 2.0](LICENSE).

The repository is currently pre-1.0. APIs, file formats, native packaging and plugin ABI may change while the
release milestones in [the implementation status](.agents/docs/10-implementation-status.md) are completed.
Please read [the contribution guide](CONTRIBUTING.md) and [the open-source readiness checklist](OPEN_SOURCE_CHECKLIST.md)
before sending a pull request.
