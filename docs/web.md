# Wasm and Web Audio

Oxitone compiles the existing Rust engine to one import-free `wasm32-unknown-unknown`
module. Node, Wasmtime and browsers use the same graph compiler, scheduling, synthesis,
decoders, sample edits, automation, effects, sends, sidechains, mixer and WAV/MIDI encoders.

| Capability                                                      | Wasm / browser entry                                                     |
| --------------------------------------------------------------- | ------------------------------------------------------------------------ |
| Project, Pattern, tracks, notes, mixer, automation builders     | Existing classes re-exported by `@oxitone/web`                           |
| Compile, process planar stereo PCM, transport, parameter events | `WasmEngine`                                                             |
| Sampler, multisampler/piano, slicer                             | Upload source bytes with `importSample`, then compile                    |
| Built-in synths/effects and example drums                       | Same Rust implementations; drums use the static Plugin ABI adapter       |
| WAV and MIDI                                                    | In-memory bytes from `renderWav` / `exportMidi`                          |
| Browser playback                                                | `WebAudioSession`, Worker + SharedArrayBuffer + AudioWorklet             |
| Code updates                                                    | `session.update(project)`; the example server watches its TS song source |
| Local files, N-API, CoreAudio, GPUI, Mach-O dylibs              | Native host capabilities; not executable in a Wasm sandbox               |

`Project.play/compile/renderWav/save/load`, native preset validation and
`Project.beatsForSeconds`/`tempoSpan` retain their native-host contracts, as do `beatToSeconds`,
`secondsToBeat` and `tempoAt` once the project has tempo automation. In browsers use the explicit
Wasm/Web Audio session methods, `WasmEngine.resolveBeatDuration`, snapshot JSON and
in-memory asset/preset descriptors. There is no implicit Node polyfill or native addon
download. Import `@oxitone/web` in browser code; `oxitone` remains the native umbrella.

## Build and run

From a checkout, after `pnpm install --frozen-lockfile && pnpm build`:

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

Open the displayed URL (default `http://127.0.0.1:4173`). Use `OXITONE_WEB_PORT` if
that port is occupied. Click Play to authorize the browser's AudioContext. Space
toggles playback; the timeline seeks to any sample position. The page supports system
light/dark appearance, an output waveform, parameter/graph updates and an 8-second WAV
download. Choose a **Resampling** tier beside **Download 8 s WAV**. You can export
24-bit PCM before clicking Play. The demo uses the snapshot's rate (48 kHz for Glass)
until playback loads a project at the AudioContext rate.
Edit `examples/web/src/song.ts` while playing. The server rebuilds and updates
the accepted graph. Syntax, runtime and Rust validation failures retain the prior song.

The Wasm artifacts are generated at `packages/web/dist/oxitone.wasm` (full, exported as
`@oxitone/web/oxitone.wasm`) and `packages/web/dist/oxitone-lite.wasm` (compact realtime
player, exported as `@oxitone/web/oxitone-lite.wasm`). Package prepack builds both with the
dedicated `wasm-release` profile (`opt-level = 3` for realtime DSP/render crates,
`opt-level = "z"` for external dependencies and cold control/decode crates, fat LTO,
`panic = "abort"`, symbol stripping, and path remapping). The default binaries use
standard WebAssembly SIMD128. For hosts without SIMD128, build the scalar variants
with `OXITONE_WASM_SIMD=0 pnpm build:wasm`. Both builds use the same filter lengths
and sample precision. If Binaryen's `wasm-opt` is on
`PATH`, `scripts/build-wasm.mjs` runs `wasm-opt -Os` automatically (set `OXITONE_WASM_OPT=0`
to skip or `OXITONE_WASM_OPT=1` to require it). Use `pnpm build:wasm:lite` for the lite
artifact only, or `node scripts/build-wasm.mjs --features <list> --out <path>` for custom
Cargo feature subsets (`compressed-decode`, `decode-flac|mp3|mp4|ogg|aac`, `midi-export`,
`wav-export`, `effects-full`, `instruments-full`, `visualizers`, `example-drums`).
`oxitone-lite.wasm` keeps WAV/AIFF PCM import, core mixing effects (`eq`, `filter`,
`compressor`, `gate`, `limiter`, `delay`, `reverb`, `chorus`, `saturator`, `utility`,
`balance`), and core instruments (`wavetable`, `sampler`, `multisampler`, `drumkit`) while
omitting Symphonia/`encoding_rs`, offline exporters, and DAW visualizers (browsers can
decode compressed audio via `AudioContext.decodeAudioData` into PCM/WAV). No binary is
checked into Git.

## Offline and non-browser runtimes

```ts
import { readFile, writeFile } from "node:fs/promises";
import { Project, Pattern, WasmEngine } from "@oxitone/web";

const project = new Project({ sampleRate: 48000, seed: 7 });
project
  .addTrack()
  .use(project.addChannel())
  .add(
    new Pattern({
      lengthBeats: 4,
      notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }],
    }),
  )
  .at({ bar: 1 });

const engine = await WasmEngine.create(await readFile("packages/web/dist/oxitone.wasm"));
try {
  engine.compile(project);
  engine.transport({ command: "play" });
  const [left, right] = engine.process(); // borrowed PCM, one block
  // Consume/copy PCM before another control command or process overwrites it.
  await writeFile("phrase.wav", engine.renderWav({ frames: 96000, bitDepth: 24 }));
  await writeFile("phrase.mid", engine.exportMidi());
} finally {
  engine.dispose();
}
```

`WasmEngine.create` accepts a URL, BufferSource or compiled WebAssembly.Module.
Each engine has its own instance and memory. Controls are synchronous and should run
in a Worker for large projects. `process()` itself has no JSON, host calls,
allocation/deallocation or memory growth; `memoryDiagnostics()` exposes allocator
counters for verification. Control calls invalidate borrowed PCM views because Wasm
memory may grow while compiling/decoding.

`renderWav` uses the same resampling, bit depth and dither options as native WAV export.
The default `resampleQuality` is `"256-sinc"`. For example,
`engine.renderWav({ frames: 96000, resampleQuality: "512-sinc" })` uses the
highest tier for sample preparation and playback interpolation. Choose
`"64-sinc"` for a faster draft. The WAV keeps the project's sample rate.
Changing the tier leaves live playback and its cursor intact. Converted PCM
for a non-default tier uses temporary memory until the export finishes.

Omit `bitDepth` for IEEE float32 or set it to `"float32"`, `16` or `24`.
Integer PCM defaults to `dither: "tpdf"`. Use `"none"` to disable it.
Float output never gets dither. Migrate numeric `32` to `"float32"` and boolean
dither flags to the corresponding mode names.

Call `engine.importSample(bytes, "wav")` to get the same `SampleInfo` as native
inspection. The full build also accepts AIFF, FLAC, MP3, M4A, MP4, ADTS AAC and
Ogg Vorbis. Check `sourceChannels`, `sourceBitDepth` (when known), `decoder` and
`channelLayoutAction` for source details. Register the decoded sample with
`project.addSample({ ...info, frames: BigInt(info.frames), assetUri: 'memory:keys' })`.
All referenced source bytes must be uploaded to each instance before compiling.
Rust verifies the declared hash and metadata and prepares each edit/rate variant.
The declared format must match the file container. Leading ID3 tags are included
in the file hash. Decoding accounts for the uncompressed source channels plus
any simultaneous stereo downmix. If those PCM planes exceed the remaining Wasm
memory budget, the import fails with `BudgetExceeded` and keeps the active graph.
An `assetUri` is descriptive here; the Wasm engine performs no file/network reads.

The raw ABI is described in
[the memory ABI specification](../.agents/docs/12-wasm-web-audio.md).
For a JavaScript-free host:

```sh
python3 -m venv target/wasmtime
target/wasmtime/bin/pip install wasmtime
target/wasmtime/bin/python scripts/smoke/wasmtime-smoke.py
```

This executes the static drum plugin, checks 1,000 blocks and allocator counters,
and writes `target/examples/wasm/wasmtime-drums.wav`.

## Browser host

```ts
import { WebAudioSession } from "@oxitone/web";

const session = await WebAudioSession.create({
  wasmUrl: "/oxitone.wasm",
  workerUrl: "/worker.js",
  workletUrl: "/worklet.js",
});
// Construct your Project at session.context.sampleRate.
await session.update(project);
await session.play(0); // call from a user gesture
await session.seek(48000);
await session.pause();
await session.dispose();
```

Bundle the package's `worker` and `worklet` entry points as separate standalone ESM files
(the Worker imports only the schema-free ABI bridge so it does not bundle Zod). The example's
esbuild configuration minifies all outputs, splits shared chunks across the page app entries,
and keeps `worker.js` and `worklet.js` self-contained. If you serve the package's unbundled
files, resolve its module dependencies with your bundler; default URLs point beside
`session.js`. Serve `.wasm` as `application/wasm`.

Web Audio needs HTTPS (or localhost), cross-origin isolation and these response headers:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

The context's actual sample rate must match the Project; mismatch is rejected.
The Worker produces Rust PCM. The worklet only copies shared PCM and outputs zeros
on underrun. Producer/consumer own separate cursors; an epoch acknowledgment prevents
old PCM from surviving pause, seek or a graph replacement. The presentation cursor
advances only as the worklet consumes PCM, including pre-loop spans and cursor wrap.
It excludes the final device/OS latency.

`ringFrames` accepts powers of two from 512 through 65536. At 48, 96 and 192 kHz
the default capacity is 4096, 8192 and 16384 frames respectively. The interactive
prefill target is 2048 frames through 48 kHz. Above 48 kHz the target scales with
the device rate and rounds up to a multiple of 256. The project block size must fit
both the interactive target and the ring.

For long arrangements, call `await session.update(project, { buffering: "playback" })`.
This queues up to two interactive windows within the existing ring. At 48 kHz the
target rises from 2048 to 4096 frames, giving the worker about 43 ms more tolerance
for scheduling stalls. Unscheduled parameter changes can take that much longer to
be heard. Seeking or pausing still flushes queued audio. Each update defaults to
`"interactive"`. An invalid policy rejects with `InvalidProject` and leaves the
previous graph and policy in place. Both modes use the same sample rate and DSP.

Use `diagnostics()` for buffered frames and underrun count. `onFault` reports fatal Worker
or worklet errors. Disposing terminates the Worker and disconnects output; an externally
provided AudioContext stays caller-owned.

During playback, `session.importSample(bytes, format)` validates the file in a
short-lived nested Worker. It shares the compiled module and has its own Wasm
memory, which increases peak memory use during import. The playback Worker checks
the file digest in 128 KiB chunks and refills the PCM queue between chunks. The
caller keeps its original buffer. Control requests stay in order, so commands
issued during import wait for it to finish. Keep the Worker URL accessible. If
the nested Worker is unavailable or takes more than 45 seconds, the import rejects
with `DeviceUnavailable`. Pause playback and retry to use the direct importer.
Each control request has 60 seconds to respond once it reaches the front of the
queue. Both success and recoverable failure start the next timeout. Adding more
requests cannot extend it. If the Worker stops responding, the session raises
`RealtimeFault` and rejects all pending requests.

Ordinary invalid updates retain the last valid graph. Compiling a large graph
still runs on the playback Worker and can exhaust its PCM buffer. Stop playback
before switching large projects. Source watch retains output on syntax, runtime
and validation errors. Run untrusted authoring in a bounded Worker to handle
infinite loops.

## Verification and limits

```sh
pnpm build:wasm
pnpm --filter @oxitone/web test
pnpm --filter @oxitone/example-web exec playwright install chromium
pnpm test:web
```

The smoke starts an isolated local server by default. Set `OXITONE_WEB_PORT` or
`OXITONE_WEB_URL` to point it at an existing server. CI passes its isolated URL.

Set `OXITONE_CHROME_PATH` to use an installed Chrome executable.
Tests force a no-device AudioContext sink (`sinkId: {type: 'none'}`), verify it and
also launch Chromium with `--mute-audio`. They fail if a no-device sink is unavailable.
A test tap copies 8192 frames from the production AudioWorklet before the silent sink.
It compares two independent quiet signals against the direct Wasm output and checks
for underruns. It also imports the signal during playback and checks recovery
from a truncated file. Use `OXITONE_WEB_LIVE_IMPORT=1 pnpm test:web` to exercise
a 64 MiB float WAV plus its header and check cursor progress during import.
Set `OXITONE_WEB_TEST_SAMPLE_RATE` to test each supported clock.
The interactive demo plays only when you press Play.
`OXITONE_WEB_FULL_SONGS=1` also exercises the prepared melodic dubstep song in the browser.
With the prepared native song and assets, run
`OXITONE_WEB_FULL_SONGS=continuous node examples/web/scripts/smoke.mjs` to play a
complete loop at the test context rate. It verifies that playback reaches the end,
writes cursor, peak and buffering observations to `target/examples/wasm/full-browser-trace.json`
and fails if the loop added any underruns. Run on an otherwise idle machine for timing comparisons.

After preparing and rendering the native song, `pnpm example:horizon:wasm`
renders the full piano/electronic arrangement, checks every section for sound,
compares every PCM sample against native output, and records process p95/p99 and memory
counters. The report checks both PCM24 headers and records each channel's maximum
error in LSB, RMS error and signal-to-error ratio. Equal channels have zero error
and a null ratio. For extra zero-based starting bars, run
`OXITONE_WASM_PROFILE_BARS=40,48,56 pnpm example:horizon:wasm`. Each region uses
200 warmup blocks and 4000 measured blocks. The report separates wall time and
thread CPU time where the runtime exposes `process.threadCpuUsage`. Timing includes
the Wasm bridge. Output/report files go into `target/examples/wasm`.

The ABI limits JSON to 16 MiB and binary transfers to 64 MiB per command.
The direct importer uploads larger samples in 8 MiB chunks. A file may contain up to 256 MiB
plus 44 bytes, enough for a stereo WAV with the maximum 256 MiB of exported PCM.
Decoding and compiling must still fit in the 1 GiB of Wasm linear memory. A raw host can stream long exports
using `process`. Rust checks the minimum memory needed for sample preparation before
compiling. If that exceeds the limit, the call returns `InvalidProject` and preserves
the active graph. The estimate excludes fragmentation and new graph state.

The full demo uses 217 recordings. It fits at 48 kHz, but preparing those same
samples at 88.2 kHz or above exceeds the memory limit. Use the native renderer for
that arrangement at high rates. The player never lowers precision or changes the
context clock to make a project fit. Browser verification uses desktop Chromium.
Wasm traps/OOM poison the instance and require recreation; they are distinct from
recoverable validation errors. Mobile, Safari/Firefox, background-tab scheduling,
multi-hour playback and device-loopback latency remain unverified. OXP defines
the `wasm32-oxp` packaging target for cross-architecture distribution (see [OXP](oxp.md)),
while a dynamic Wasm plugin linker and browser GPUI port remain outside the current build.
