# Authoring and native API guide

This guide describes the current development API. Exact exported types and options
live in `packages/*/src`; the versioned wire contract is documented in
[04-api-contracts.md](../.agents/docs/04-api-contracts.md). Runtime errors expose a
stable `code` through `OxitoneError`, plus a message and optional details/path.

## Package entry points

The browser/Wasm entry is `@oxitone/web`. It reuses authoring classes and adds
`WasmEngine` (memory assets, block processing, WAV/MIDI bytes) and `WebAudioSession`
(Worker + AudioWorklet playback). See [Wasm and Web Audio](web.md) for setup,
API examples, watch, platform boundaries and verification.

| Package               | Use                                                                             |
| --------------------- | ------------------------------------------------------------------------------- |
| `@oxitone/core`       | Project, builders, instrument/plugin helpers, automation and project files      |
| `@oxitone/samples`    | `importSample` metadata and normalized WAV caching                              |
| `@oxitone/midi`       | SMF export facade and option/report types                                       |
| `@oxitone/oxp`        | OXP packaging SDK (`OXP1` solid & bundle), verifier, typegen, resolver          |
| `@oxitone/protocol`   | Schemas, wire types, canonical encoding and error codes                         |
| `@oxitone/soundpacks` | CC0 and CC-BY sampled pianos, orchestral kits, and drum kits                    |
| `oxitone`             | Unified Project/builders, presets, sample import, native facade & `oxitone/oxp` |
| `@oxitone/native`     | Lower-level engine facade, `.oxp` registration and native binary resolver       |
| `@oxitone/cli`        | `oxp`, `daw`, `preview`, `build`, `inspect`, `render`, `export-midi`, `doctor`  |

The generated native package is a build artifact interface, not an authoring API.

The authoring entry points also export the named contracts `ProjectEdit`,
`ArrangementEdit`, `InstrumentRef`, `EffectRef`, `ChanceOptions`, `WaveKind`, `Curve`
and `CurveKind`. `oxitone` and `@oxitone/native` export `CompileOptions` and
`RenderPosition`; reusable helpers do not need imports from internal source files.
`PluginConfig.parameters` and `.resources` are read-only maps in both the type
contract and runtime; derive new configurations with `withParameters`/`withHost`.

## Time, notes and clips

`new Project({ name?, seed?, sampleRate?, blockSize? })` creates an editable project.
Defaults are 48 kHz and 128 frames. Keep a fixed seed for reproducible chance,
probability and export dither. `setTempo(bpm, curve?)` and
`addTempoSegment({startBeat, bpm, curve?})` support step, linear and exponential
changes; BPM is 20..999. Time signatures change at bar boundaries.

`addTrack(name?)`, `addChannel(options?)` and `track.use(channel)` establish the
arrangement. A Pattern has a positive `lengthBeats` and notes with `pitch` (0..127),
`start`, `duration` and `velocity` (0..1). Place it with
`track.add(pattern).at({bar: 1, beat: 0})`. Bars start at 1; beat offsets start at 0.
Note start/duration and clip lengths use beats; envelope times use seconds.

`project.addPattern({ lengthBeats, name, notes })` registers a Pattern without
placing it on a track. Both `name` and `notes` are optional. The DAW writes
`project.configure({ kind: "createPattern", lengthBeats: 4, notes: [] })`
when creating an empty Pattern. You can edit the notes in this array or in the piano roll.
Add `placeOnNewTrack: "Keys"` to the same `createPattern` edit to create a
Wavetable channel at level 0.5 and a track of the same name, with the pattern
placed at bar 1. **+ Instrument track** uses this single undoable edit.

Pattern and sample clips expose read-only `track` and `startBeat` properties.
Use `clip.relocate(destinationTrack, startBeat)` or `project.arrange(...)` to move
them, keeping track membership, snapshots and revision in sync. Sample
`fitBars()` uses the current clip position and current time-signature map.
Invalid `configure`/`arrange` inputs fail with `InvalidProject` before mutation.

Use `chord` and `arp` for generated note arrangements; their option types are
exported from core. Track `enabled`, `midiChannel` and `tempo` are editable. Track
tempo overrides its note and sample-clip clock; the Project tempo remains the shared
Channel instrument/effect clock.

Snapshots are detached wire data. `project.snapshot()` does not expose the live
builders. `revisionBigInt` retains the complete u64 revision; `revision` is a number
convenience and rejects values beyond JavaScript's safe-integer range.

## Instruments and mixer

```ts
import { drumkit, wavetable, sampler, slicer } from "@oxitone/core";

const synth = wavetable({
  oscA: { bank: "analog", position: 0.35, octave: 1, unison: 7, detune: 18 },
  oscB: { wave: "sine", octave: 0, level: 0 }, // Silent FM source.
  sub: { wave: "triangle", octave: -1, level: 0.15 },
  fm: 0.12,
  filter: { type: "lowpass", cutoff: 6000 },
  amp: { attack: 0.01, decay: 0.3, sustain: 0.65, release: 0.2, decayCurve: -0.4 },
  lfo2: { shape: "triangle", rateHz: 2 },
  modulation: [{ source: "lfo2", target: "positionA", amount: 0.2 }],
});
const keys = sampler(sample, { rootKey: 60, loop: "forward" });
const chops = slicer(sample, { slices: { grid: 8 }, tempoSync: "repitch" });
const kit = drumkit(
  [
    { sample: kickSample, rootKey: 36, role: "kick" },
    { sample: closedHatSample, rootKey: 42, role: "hat", pan: 0.25, chokeGroup: 1 },
    { sample: openHatSample, rootKey: 46, role: "hat", pan: 0.25, chokeGroup: 1 },
  ],
  { playMode: "oneshot", kick: { level: 1.15 }, hat: { decay: 0.55 } },
);
channel.instrument = chops;
```

These return declarative InstrumentRefs. Omitted controls use Rust defaults.
Synth A/B each have octave (integer −4..4), additive pitch (−24..24 semitones),
level, unison and stereo spread. Banks are `pair` (wave/morphTo), `analog`, `digital`, `vowel`, `pwm`, `fmMetallic`,
`hardSync`, `acidReso`, `growl`, `supersawCluster`, `glassBell`, `organDrawbar`
and `foldSine`; warp modes are `off`, `bend`, `asymmetric` and `sync`.
The built-in `additive(options?)` (`oxitone.additive@1.0.0`) adds a 64-partial
harmonic additive synthesizer, `noise(options?)` / `whiteNoise(options?)`
(`oxitone.noise@1.0.0`) provide a stereo multi-color & white noise generator
(`white`/`pink`/`brown`/`blue`/`violet`/`crackle`), and `wavetablePreset()` /
`additivePreset()` / `noisePreset()` provide ready-to-use preset instruments and
`ChannelPreset` builders. FM and ring use
B to modulate A before oscillator levels are applied. The centered Sub has its own
octave and sine/triangle/saw/square/pulse/rounded waveform, independent of A/B tuning.
Two LFOs, curved amp/filter/mod envelopes and four macros feed up to eight modulation
routes. LFO rates use Hz. See the [synthesis contract](../.agents/docs/13-electronic-production.md)
for ranges, modulation scaling and bandwidth limits. GPUI shows these source values
and waveforms in Oscillators, Modulation and Matrix pages; code/watch controls them.

### Noise atmospheres and sweeps

```ts
const bed = noisePreset("distantWind", { seed: 92, drift: { rateHz: 0.23, pan: 0.32 } });
const riser = noisePreset("edmWhiteRiser", { sweep: { beats: 8 } });
const raw = whiteNoise({ filter: { type: "off" }, level: 0.1 });
```

The note triggers the instrument. Set the note length to eight quarter notes for
the rise above. `sweep.toHz` sets the destination from `filter.cutoff`. Positive
`curve` accelerates the sweep and negative values slow it down. `fade` spans −1
(fade out) to +1 (fade in). `filter.lowCutHz` works independently of the main
filter. Use `createNoiseChannelPreset(id, overrides?)` with `applyPreset` for the
factory effects. See the [noise bank and complete example](../examples/offline/docs/NOISE.md).

Sampler resources must refer to a Sample in the target project. `drumkit(regions, options?)`
builds the native sampled drum machine (`oxitone.drumkit@1.0.0`, state schema
`oxitone.drumkit.pads@1`), supporting 1–256 non-overlapping `(key, velocity)` pad
regions with `role` (`kick`/`snare`/`hat`/`tom`/`cymbal`/`perc`), `gain`, `pan`,
`tuneSemitones`, mutual `chokeGroup` (0–16), `playMode` (`oneshot`/`gate`), stereo
`tone` tilt EQ, and per-role `level`/`tune`/`decay` macros; see `oxitone/soundpacks`
(`drumKit`, `addDrumChannel`) for 8 curated public-domain drum kits. Slicer also accepts
explicit `{start: {frames: bigint | number}, end?, rate?, level?, pan?, reverse?}`
markers, beat markers or `{onset: {algorithm: 'onset-v1', sensitivity?}}`.
`triggerNote` defaults to 60; `playMode` is oneshot or gate. Slice tables are immutable
during playback; update the Session after changing them.

Channel controls are `level` (0..2), `pan` (-1..1), `swing` (0..1), `mute`, `solo`,
`mixerChannelId` and an ordered `effectChain`. `addEffect(ref)` appends an insert.
`project.master` and `addMixerChannel({name?, ...})` expose bus controls and inserts.
`bus.send(destination, {ratio?, preFader?, sidechain?})` creates a send;
`removeSend(destination)` removes it. Rust rejects routing and detector cycles.

EffectRefs contain `pluginId`, `pluginVersion`, declared `parameters`, and optional
`mix` (0..1) / `bypass`. Built-ins are `oxitone.eq`, `clipper`, `filter`,
`phaser`, `reverb`, `compressor`, `delay`, `gate`, `chorus`, `saturator`, `utility`,
`distortion`, `multiband`, `nonlinear-filter`, `compactor`, `multiband-dynamics`,
`resonator`, `frequency-shifter`, `pitch-shifter`, `flanger`, `convolver`, `bitcrush`,
`tape`, `spreader`, `limiter`, `transient-shaper`, `maximizer`, `balance`, `de-esser`,
`auto-pan`, `exciter`, `stereo-imager`, `dynamic-eq`, `multiband-transient`,
`spectral-balancer`, `bus-compressor`, `warmth`, `bass-enhancer`, `bass-contour` and
`isolator`, each at plugin version `1.0.0`. Parameter IDs are validated against the descriptor;
unknown IDs fail compile. Inserting an effect changes the graph and requires update.

`oxitone.distortion` offers soft/hard/fold/asymmetric modes (0..3), `driveDb`,
`outputDb`, `toneHz` and `bias`, with 4× oversampling and 36 frames of compensated
latency. `oxitone.multiband` has bounded upward/downward compression, `depth`, two
crossovers and three band trims. Its broad complementary bands reconstruct the input
at unity gain. Delay adds `pingPong` (0/1), `highpassHz`, `ducking` (0..1),
`stereoOffset`, `saturation`, `modRateHz` and `modDepth`.
Every insert retains the same host `mix` and `bypass` controls.
The typed `effect()`/`convolver()` helpers and production processor controls are
documented in [Electronic effects](effects.md).

`softPiano(bank, options?)` and `grandPiano(bank, options?)` map recorded piano
samples onto the native multisampler. A `PianoBank` has `keyRange: [21, 108]` and
2–8 `layers`, ordered soft to strong; each layer contains `{sample, rootKey, gain?}`
with the same unique roots (maximum 256 total regions). Samples are existing
`project.addSample(...)` references. Key zones use nearest roots; velocity zones
are equal partitions of 1–127. Grand uses every layer; Soft maps the quietest two
layers across all velocities and defaults to a gentler attack/longer release.
Both accept `MultisamplerOptions`; invalid banks/options throw `InvalidProject`.
These helpers do not download or embed recordings. The full-song example builds its
pianos with `multisampler(...)` from the dynamics of the `steinway-grand` soundpack that its score plays.

## Samples and persistence

```ts
import { importSample } from "@oxitone/samples";

const imported = importSample("/source/loop.mp3", {
  assetBaseDir: "/work/song",
  cacheDir: "cache",
});
const sample = project.addSample({ ...imported, musicalLengthBeats: 8 });
const clip = track.sample(sample).at({ bar: 1 }, { tempoSync: "stretch" });
clip.fitBars(2);
await project.save("/work/song/project", { assetBaseDir: "/work/song" });
const restored = await Project.load("/work/song/project");
```

Without `cacheDir`, import is read-only metadata inspection. With it, Rust publishes
a float32 WAV cache and retains source provenance. PCM never crosses into JavaScript.
`frames` accepts bigint or a safe integer; asset hash/format describe the actual
playback asset, while provenance describes the original source.

FLAC restores the full stereo difference before rounding to float32. ALAC reports
the bit depth stored in its codec configuration. For MP4 and M4A, the importer
uses the selected track's timing and a single normal-speed edit to trim encoder
delay and padding. It does not assemble a movie timeline from multiple edits.
If a previous import has damaged stereo or an incorrect length, reimport the
original and update its sample reference. Saved assets are never rewritten.

The importer honors AIFF channel layout tags, bitmaps and speaker descriptions.
Multichannel downmix keeps the front pair at unity, sends the center to both
channels at 1/√2, and sends each surround to its own side at 1/√2. Oxitone
retains the LFE at half amplitude in both channels. Check peaks after summing
before converting to an integer delivery format.

Sample edits are non-destructive descriptors. Clip `tempoSync` supports off, repitch
and `wsola-v1` stretch. `fitBeats`, `fitBars` and `fitToContent` update the clip's
musical duration. Repitch changes speed and pitch; stretch preserves pitch.

`Project.save` copies verified assets into a portable directory and atomically
publishes its canonical manifest. `Project.load` returns editable builders and
retains the asset base for future compile/render/save. `Project.fromSnapshot`
restores wire data, with an optional `assetBaseDir`. Lower-level `loadProject`
returns `{snapshot, assetBaseDir}`; `saveProject` accepts a snapshot directly.
Missing or changed assets fail with `AssetUnavailable`; incompatible major versions
fail with `ProtocolVersionUnsupported`. Preset files are still a planned feature.

### Choosing a render format

Use the default float32 WAV for intermediate mixes and stems. It preserves the
engine's PCM precision. Bus sums use float64, while the engine and plugin buffers
use float32. Importing float64 or integer PCM32 rounds to float32. Increasing the
project sample rate cannot restore detail missing from the source.

`resampleQuality` is optional. The native and Web renderers use `"256-sinc"`
by default. Use `"64-sinc"` for a faster draft or `"512-sinc"` for the widest
passband near the Nyquist frequency. The same tier applies to sample preparation,
variable-speed playback and any rate conversion before encoding. All files and
stems in one render share it. Set bit depth, dither and encoder options separately.

```ts
await project.renderAudio({
  path: "master.wav",
  resampleQuality: "512-sinc",
  formats: [
    { format: "wav", path: "master.wav", bitDepth: 24 },
    { format: "mp3", path: "preview.mp3", quality: 0 },
  ],
});
```

The CLI accepts the same tiers with `--resample-quality`. In the desktop export
dialog, use **Resampling**. The numeric `quality` option (`--quality` in the CLI)
controls MP3 or Ogg VBR encoding.

For integer delivery, choose 24-bit WAV or FLAC. Integer outputs apply TPDF dither
by default. WAV and FLAC keep the render rate and frame count, including
176.4, 192, 352.8 and 384 kHz. FLAC uses 24-bit PCM when the requested depth
is omitted or `"float32"`. Set `dither: "none"` to compare FLAC with a WAV
of the same integer depth sample for sample. With dither on, each output
position gets a separate deterministic noise sequence. For devices limited
to 96 kHz, set `sampleRate` explicitly. MP3 and AAC top out at 44.1 or
48 kHz. Their default 192 kbps settings can attenuate the upper treble. Try
`{ format: "mp3", quality: 0 }` for VBR or
`{ format: "m4a", bitrateKbps: 320 }` for AAC on macOS.
Raw ADTS AAC carries encoder delay and padding. For frame alignment, use WAV,
FLAC or the M4A container.

FLAC files also report `flacStreamableSubset`. A custom rate above 65,535 Hz
that is not a multiple of 10 (for example, 96,001 Hz) requires the STREAMINFO
metadata to recover the rate. In this case the flag is `false` and macOS system
decoders may return zero frames. For Mac playback at the original rate, use WAV.
Alternatively, select a rate your player supports, such as 96,000 Hz.

Check `report.files` for the actual settings of each master and stem.
Each file lists its output `sampleRate`. WAV and FLAC also list `bitDepth`
and `dither` (always `"none"` on float WAV). MP3 CBR and macOS AAC list
`targetBitrateKbps`, the closest supported target at that output rate.
AAC uses a long-term average. The average computed from file size can differ.
MP3 VBR and Vorbis omit this field. MP3 CBR includes timing information for
gapless playback even when a separate, larger metadata frame is needed.

### Mixing down one track

Render a finished track to audio to save CPU in a large project:

```ts
const report = await project.mixdownTrack(bass, { path: "bounces/bass.wav" });
```

The file holds the track's instruments, channel effects, level and pan, before any bus. It covers
the whole project, so it lines up when placed at bar 1. Other tracks' automation clips still apply.
The track renders even if it is switched off, muted or another track is soloed.

To replace the track, play the file through a channel on the same bus and switch the track off:

```ts
import { importSample } from "@oxitone/samples";

const sample = project.addSample(importSample("bounces/bass.wav"));
const audio = project.addChannel({ name: "Bass audio", mixerChannelId: bus.id });
project.addTrack("Bass audio").use(audio).sample(sample).at({ bar: 1 });
bass.enabled = false;
```

A channel whose tracks are all switched off stops running its instrument and effects. Muted tracks
keep running. Switch the track back on to edit it again.

A switched-off track also stops playing its own automation clips. If one of them controls a bus, the
tempo or another track, move it to a track that stays on. **Bounce in place** in the DAW does all of
this for you. See [Bouncing a track in place](preview.md#bouncing-a-track-in-place).

Keep the default 32-bit float for this. The signal is ahead of the limiter, so peaks can pass
0 dBFS and would clip in integer or compressed formats. A track that feeds several buses is summed
into one file, which cannot rebuild that routing. Effects keyed from other tracks, such as sidechain
ducking on a bus, keep working in the project and are not part of the file.

Pass `tap: "master"` to hear the track through its buses, sends, the master chain and the limiter.
From the CLI, use a track name or ID:

```sh
oxitone render src/song.ts --track Bass
oxitone render src/song.ts bass.flac --track Bass --tap master
```

### Ogg Vorbis export

```ts
import { encodeOggVorbis } from "oxitone";

const report = renderWav(engine, snapshot, { path: "mix.wav" });
const info = encodeOggVorbis({ path: "mix.wav", output: "mix.ogg", quality: 0.4 });
// or a frame range of it: { startFrame: 44_100n, frames: 441_000n }
```

`encodeOggVorbis` converts an importable file or frame range on a native host and
publishes the Ogg file atomically. It preserves the source rate up to 200 kHz and
rejects higher rates. Project renders can resample to 176.4 or 192 kHz.
Both paths pass float32 PCM to [oxivorbis](https://docs.rs/oxivorbis/0.1.0/oxivorbis/).
Quality defaults to 0.4 for a sample and 0.5 for a project render. Values from
0 to 1 map to oggenc 0 to 10. Values from −0.2 to 0 map to oggenc −1 to 0.
Identical input and settings produce reproducible bytes within an encoder version.
The result reports `encoder: "oxivorbis"`. Existing Ogg files remain readable.

## Automation and live changes

`createAutomationNamespace()` supplies constant, line, curve/polyline, gate, wave,
sine/cos and deterministic chance sources. Sources combine through map, clamp,
invert, scale, offset, mix, add, multiply, min/max and quantize.
Bind with `channel.automate(parameterId, source, options?)` or the corresponding
Project/MixerChannel API. Lane output is normalized 0..1; the descriptor maps it
to physical units. For pan, 0.5 is center.

Insert targets use `insert.<index>.mix`, `insert.<index>.bypass` and
`insert.<index>.parameter.<pluginParameterId>`. Bus send automation uses
`send.<destinationId>.ratio`. Project tempo automation is compiled into the effective
tempo map. Slicer `tempoFactor` is reserved for the host.

`session.setParameter(entityId, parameterId, value, atFrame?)` accepts physical
values and uses the normal native parameter queue/smoothing. Automation overrides
a host change at the same frame. Audio-rate and control-rate behavior comes from the
descriptor; authoring mutations alone do not update an already compiled Session.

## Sessions, export and CLI

Each WAV export `start`/`end` position must contain exactly one of `bar`, `beat`,
`seconds`, `frames` or `marker`. Native facade positions use wire representations:
`beat` is a rational `{ numerator, denominator }`, and `frames` is a decimal string.
Mixing representations is rejected with `InvalidProject`. Native request
validation uses `OxitoneError`; sample-frame numbers passed to `setParameter`
must be safe integers (use bigint for the full u64 range).

For headless processing/tests, use `project.compile({ audioBackend: 'simulated' })`
or `createEngine({ audioBackend: 'simulated' })`. Transport, parameters and diagnostics
use the actual Rust renderer with an in-memory sink, without opening a system audio
device. An older addon that cannot confirm this mode is rejected before playback.

`await project.compile(options?)` returns a Session. `await project.play(position?,
loop?)` compiles current authoring and starts device playback. Position supports
bar/beat, marker, seconds or frame; loop bounds use absolute frames. Session exposes
play, pause, stop, seek, update and dispose. `await session.update()` keeps the engine
ID; rejected compilation preserves the old compiled graph. Always dispose sessions
you no longer use. Device playback is separate from offline rendering.

Native playback defaults to `deviceRatePolicy: "adapt-device"`. This can change
the system-wide output rate. Choose `"resample"` to keep the device clock and
convert on the render worker.

After playback starts, `await session.outputLatency()` gives both clocks in Hz.
`projectSampleRate` is the project rate. `deviceSampleRate` is the negotiated
output rate, including any fractional Hz. All latency counts in `frames` and
`breakdown` use the project clock. The render report lists the graph's own
latency separately as `graphLatencyFrames`.

Direct playback requires a fixed callback size equal to the project block size,
matching sample rates and callback-safe plugins. Devices with varying callback
sizes use buffered playback. For these devices, `breakdown.deviceBuffer` reports
the largest request for the active configuration in project frames.

For buffered playback, `renderAheadBlocks` accepts 2 to 16 blocks and defaults
to 4. Raising it gives the worker more time to absorb scheduling delays and
increases the wait before an edit can be heard. At 48 kHz with 128-frame blocks
and a matching device, moving from 4 to 8 blocks adds about 10.7 ms when the
device imposes no larger minimum. Check `xruns` in `await session.diagnostics()`
for actual underruns. A missed worker deadline can still be covered by the ring.

Each short read adds one to `xruns`. The native output keeps the available audio
and fills the missing tail with silence. Each `Underrun` message reports the
number of zero-filled and requested device frames. Its `frame` is the project
cursor. The busiest channel reflects the most active notes in a recent block.
It is a debugging hint and can be unknown after a graph change.
`ringOccupancyFrames` samples the queue after a write. Divide device frame
counts by the corresponding `deviceSampleRate` to get seconds.

With `deviceChangePolicy: "pause"`, a change of default output pauses transport
and retains the original route. If the current device changes its rate, buffer
size, output streams, virtual format or preferred stereo pair, Oxitone silences
the old callback on notification and reads the new settings without changing
them. It updates the converter, channel mapping and latency, and falls back to
buffered playback when direct mode is incompatible. Call `session.play()` to
resume. If the device is removed or the new format is unavailable, playback and
latency queries return `DeviceUnavailable`. Compile a fresh session with a usable
output device before resuming.

`project.renderAudio({path, ...})`, `session.renderAudio(...)`, `project.renderWav({path, ...})` and `session.renderWav(...)` use the Rust offline
renderer, including sample decoding (`8/12/16/20/24/32`-bit PCM and IEEE float32/float64 converted to float32), PDC, effects, and single-pass multi-format export (`wav`, `flac`, `mp3`, `ogg`, and macOS `m4a`/`aac`, plus simultaneous multi-target `formats`). When a lossy codec requires a different sample rate, the renderer uses the selected `resampleQuality` and reports the actual `{ format, sampleRate }` per file alongside duration, peak, true peak, LUFS, and graph latency.

An explicit path defaults to `ifExists: "replace"`. To keep earlier takes, use
`{ path: "mix.wav", ifExists: "number" }` and read `report.files[0].path`
for the actual filename. Concurrent renders get distinct names. Numbering works
for one master file or one stem directory. Separate target paths or multiple
master files in the same numbered render raise `InvalidProject`.

Report levels (`peakDbfs`, `truePeakDbfs` in dBTP and `integratedLufs`) measure
the encoder input after sample-rate conversion. Quantization or lossy coding can
change these levels. A file with all samples below full scale can still have an
intersample peak above 0 dBTP.

From the repository root, use FFmpeg and ffprobe to check the actual files without
opening an audio device or changing the mix.

```sh
pnpm check:delivery master.wav release.mp3
pnpm check:delivery --ceiling -1 release.m4a release.ogg
```

The command prints one JSON object per input. It decodes the first audio stream,
counts individual channel values above full scale and estimates true peak using
4× oversampling. The default reports peaks above 0 dBTP. With `--ceiling`, a peak
above the requested dBTP limit also causes a nonzero exit. Unreadable files fail
the check. Each file is checked independently. Different decoders or reconstruction
filters can yield slightly different peaks.

`exportMidi({path, ...})` produces deterministic SMF Type 1 without importing MIDI.
Unmapped audio parameters are reported as skipped automation. The 16-channel limit
applies only during MIDI export; arrangement, audio compilation, preview and WAV
rendering do not require MIDI assignments. Exporting more note tracks requires
explicit shared `midiChannel` assignments (1..16), otherwise `MidiChannelLimit` is
returned. Apply those assignments to an export snapshot copy to keep the audio project
independent; the full-song example does this in `full/midi-export.ts`.

`oxitone create` opens an interactive setup in a terminal. Choose with the arrow keys
or 1 and 2, then press Enter. Basic terminals use numbers. Ctrl+C cancels before
any writes. A path or `-y` / `--yes` skips prompts. Defaults are `my-song`, a
starter with four editable notes, and 120 BPM. `--template empty` starts without
tracks. Choose **+ Instrument track** and draw a note before exporting it. Use `--bpm 20` through
`--bpm 999` to set the initial tempo. `--json` returns the path, kind, entry,
template and BPM and requires a path or `--yes`.

`oxitone init [directory|song.oxi]` creates an editable project named after its
folder or file. Use a new `.oxi` path or a new or empty directory (default `.`).
Existing `.git` metadata and a regular `.DS_Store` file are left intact. Choose a
location outside generated and dependency directories for a TypeScript folder.
The command checks the workspace SDK before writing the starter and never installs
packages. Open the result with `oxitone daw song.oxi` or, inside a folder, `oxitone daw .`.
Run `oxitone render` in a trusted source folder to render its declared entry offline.
A portable `oxitone.project.json` takes precedence. Omit the output to produce WAV
beside a standalone file or at the project root, with the input stem (`song` for
portable directories). Subsequent takes append `-2`, `-3`, etc. Explicit
`--format` changes the default extension, and stems go in a `-stems` directory.
Rendering does not build a player, JavaScript bundle or WebAssembly module.
An explicitly supplied directory always uses the data-only portable loader.
To choose an output, pass the entry directly to `oxitone render src/song.ts song.wav` or
`oxitone export-midi src/song.ts song.mid`. Source files execute in a worker
with the runtime's permissions. Use trusted code only.

For a custom editor, `ProjectDocument.open({ entry }, signal?)` from
`@oxitone/cli/source` accepts an optional `AbortSignal` while opening a trusted
project. Aborting rejects the pending open with `signal.reason` and cancels its
source evaluation. Once the promise resolves, call `document.close()` to release
the document. Aborting the original signal leaves that live document open.

The export commands also accept a snapshot JSON file, portable project directory or its
`oxitone.project.json`. Snapshot assets resolve relative to the input file. Explicit relative
output paths use the current working directory.

```sh
pnpm --filter @oxitone/cli exec node dist/index.js doctor
pnpm --filter @oxitone/cli exec node dist/index.js render /path/phrase.snapshot.json /path/phrase.flac --bit-depth 24 --resample-quality 512-sinc
pnpm --filter @oxitone/cli exec node dist/index.js export-midi /path/phrase.snapshot.json /path/phrase.mid
pnpm --filter @oxitone/cli exec node dist/index.js render /path/chops-project /path/chops.mp3 --bitrate-kbps 320
```

CLI failures return JSON diagnostics on stderr with exit code 1; invalid command
usage returns exit code 2. `preview <entry.ts>` launches the read-only GPUI app and
dependency watcher. `build <entry.ts> [-o project.mjs] [--watch]` creates one ESM code
artifact from local modules; Preview executes the same bundled representation.
See [preview and global CLI usage](preview.md).
Low-level consumers can use `createEngine`, `registerOxp`, `inspectOxpNative`,
`compile`, `enqueueTransport`, `renderWav`, `exportMidi`, diagnostics and `dispose`
from `oxitone`. Standalone `.oxp` plugins register with `registerOxp(engine, { path, expectedOxpHash?, expectedBinaryHash?, target? })`
or declaratively via `oxitone.json` `plugins.dependencies`; raw dynamic libraries can also register explicitly
with `registerPlugin`. Pass `createEngine({ loadBuiltins: false })` to run a decoupled host with zero
statically registered built-ins and load plugins exclusively via `.oxp`. Loading and Plugin ABI validation
occur on the control thread. See [the OXP & Plugin ABI guide](oxp.md) and the
[plugin ABI specification](../.agents/docs/08-plugin-abi.md).

The [drum-machine example](../examples/drum-machine) demonstrates a complete dynamic
instrument/effect chain, including host parameter changes, automation, hash checking
and project restore. Run `pnpm example:drums` after `pnpm build`. Its source builds
local unsigned development libraries and explicitly selects `allowPlugins: "any"`.
Instrument parameters use their descriptor IDs (the example uses `volume` and
`decay`); channel controls such as `level` and `pan` take precedence over instrument
parameters with the same name. Saved projects retain plugin IDs and versions;
register the matching `.oxp` packages or libraries on the engine used to render their snapshots.

`project.registerOxp({path, expectedOxpHash?, expectedBinaryHash?, target?}, {allowPlugins?})`
(or fluent `project.withOxpRegistration(...)`) and `project.registerPlugin(...)`
retain validated paths and hashes for subsequent compile/play/render calls, and
register with an existing Session. `project.withPluginPolicy(policy)` sets the default
trust policy (`"signed-only"` or `"any"`). Use `plugin()`, `instrumentPlugin()`, and
`effectPlugin()` (with generated `.oxitone/plugins.d.ts` module augmentation from
`oxitone oxp typegen`) to author typed, path-free plugin references.
`session.registerOxp` / `session.registerPlugin` affect that Session;
`session.pluginDiagnostics()` reports per-plugin faults. Register before compiling
when selecting a different trust policy: an existing Session keeps its engine policy.
`getPluginInfo(engine, id, version)` reads authoritative native descriptor metadata
(`format: "builtin" | "oxi" | "oxp" | "vst3"`, `abiMajor: 1 | null`).
Registration is runtime configuration and is not saved into the project snapshot.

## Offline audio inspection

`project.inspectAudio()` renders the current authoring state. `session.inspectAudio()` renders the last compiled snapshot and its queued parameter events. Each run publishes a PNG overview and a standalone `analysis.json` from the same measurements. The returned index points to both files.

```ts
import { readAudioAnalysis } from "oxitone";

const phrase = await project.inspectAudio({
  path: "out/inspection",
  start: { bar: 25 },
  end: { bar: 27 },
  taps: [{ stage: "master" }, { stage: "instrument", channelId: lead.id, port: 0 }],
  includeAudio: true,
});
const data = await readAudioAnalysis(phrase);
const leadNotes = data.events.filter((event) => event.channelId === lead.id);
const leadOutput = data.signals.find((signal) => signal.tap.stage === "instrument" && signal.tap.channelId === lead.id);
console.log(leadNotes, leadOutput?.regions);
```

```sh
oxitone inspect song.ts out/inspection --bars 25..27 --audio
oxitone inspect song.ts out/inspection --bars 25..27 --tap master --tap instrument:chn_lead --json > phrase.json
jq '{projectName, noteOnCount, bandPeakBoundariesHz: .spectrum.bandPeakBoundariesHz, signals: [.signals[] | {name, tap, rmsDbfs, bandPeaksDbfs}]}' phrase.json
oxitone inspect song.ts out/inspection --bars 25..27 --tracks trk_keys,trk_bass
oxitone inspect song.ts out/inspection --bars 25..27 --without trk_kick
oxitone inspect song.ts out/inspection --bars 25..27 --bypass fx_delay
oxitone inspect song.ts out/inspection --probe chn_violin --note 67@0.75 --audio
```

Ranges are half-open. The engine runs from frame zero so sustained notes, returns, automation and dynamics reach the window with their history intact. The default mix includes Master and direct bus sends. Repeat `--tap` to select an instrument output, sample clip, post-insert channel, post-fader channel, bus or direct send. A shared instrument carries the combined performance of its feeding tracks. `--tracks` auditions selected clips through the project graph. `--without` and `--bypass` render a baseline, variant, signed difference and a repeat baseline to measure plugin variability. `--probe` uses keys played by the project when notes are omitted.

`--json` streams the complete document to stdout. Read a saved copy with `readAudioAnalysis("phrase.json")` or validate it with `audioAnalysisSchema` from `@oxitone/protocol`. The document includes project and routing IDs, sample placements, scheduled notes, section markers, per-region levels and time-aligned spectra. For a small model input, select the bars and taps of interest and extract the measurements you need with a query like the one above. [JSON Schema](../schemas/audio-analysis.schema.json)

For a captured spectrum, `signals[s].spectrogramDbfs[c][b]` is the peak level in time column `c` at frequency `spectrum.bandCentersHz[b]`, rounded to 0.1 dB. The column spans `[columnEdgesFrames[c], columnEdgesFrames[c + 1])` in absolute render frames. Values below the PNG display floor are retained. A null cell has zero power. A null matrix identifies a level-only tap. The same interval also has stereo RMS and six wide-band peaks.

Each run publishes a fresh subdirectory with `observations.md`, a streamable `events.ndjson`, separate catalog and measurement files, and optional float32 stereo WAVs at project rate. The tap positions, clocks and level units are defined in the [inspection specification](../.agents/docs/26-audio-inspection.md).

## Presets

```ts
import { createChannelPreset, savePreset, loadPreset, applyPreset } from "oxitone";

const preset = createChannelPreset(channel, { name: "Soft keys", samples: project.samples });
await savePreset(preset, "/path/presets/keys.oxitonepreset.json", { assetBaseDir: project.assetBaseDir });
const loaded = await loadPreset("/path/presets/keys.oxitonepreset.json");
await applyPreset(project, channel, loaded.preset, { assetBaseDir: loaded.assetBaseDir });
await project.session?.update();
```

Instrument/effect presets use `createPluginPreset(ref, 'instrument' | 'effect',
{name?, samples?})`; `presetInstrument` / `presetEffect` extract detached references
for authoring. Effect presets can be assigned to an insert array with `presetEffect`;
their resource IDs must already exist in that project. `applyPreset` applies an
instrument or whole Channel, imports/remaps its sample IDs, and compiles a detached
candidate first. Invalid state/parameters/resources leave the original project intact.

Files contain versioned canonical metadata and relative resource URIs/hashes.
Sample bytes remain external and must be inside the preset directory. Loading
validates plugin versions, ABI major, kind, parameters, state and sample hashes.
Pass `{plugins, oxpPlugins, allowPlugins, loadBuiltins}` to file and validation helpers
for dynamic plugins. Set `loadBuiltins: false` when standalone OXP packages supply
the built-in plugin IDs. `applyPreset` inherits the project’s registration settings.
Applying a preset changes authoring only; `Session.update` adopts structural changes
at a block boundary, resetting voices. Use `setParameter` for continuous live changes.

## Pure Rust Engine Host and Plugin SDK

Declarative music authoring (`Project`, `Pattern`, synth helpers, presets, and Source-DAW)
lives exclusively in TypeScript. For Rust applications and plugin authors, the workspace
provides four pure-Rust crates:

- **`oxitone` (`crates/oxitone`) — Engine Host SDK**: Loads TypeScript-authored `ProjectSnapshot`
  values or portable project directories (`LoadedProject::open`), compiles and hot-swaps graphs,
  drives CoreAudio or simulated playback (`Engine::play` / `pause` / `stop` / `seek`), queues
  live parameters (`set_parameter`), registers standalone `.oxp` packages (`Engine::register_oxp`),
  dynamic Plugin ABI libraries, static `oxitone-plugin` entries, native traits, or macOS VST3 plugins,
  supports `EngineOptions { load_builtins: Some(false), .. }` for pure `.oxp` host decoupling,
  exports WAV/MIDI, and inspects/caches/encodes samples:

```rust
use oxitone::{AudioBackend, Engine, EngineOptions, LoadedProject, RenderOptions};

let loaded = LoadedProject::open("/path/to/my-track")?;
let mut engine = Engine::new(Some(EngineOptions {
    audio_backend: Some(AudioBackend::Simulated),
    ..Default::default()
}))?;
engine.compile_project(&loaded)?;
engine.render_wav_for_project(&loaded, &RenderOptions::new("mix.wav"))?;
```

- **`oxitone-plugin` (`crates/plugin`) — Safe Plugin ABI SDK**: Zero-dependency `std`-only
  crate for writing `#![forbid(unsafe_code)]` Plugin ABI instruments, effects, and visualizers
  (`Plugin` trait, `const` `PluginMeta` / `ParamSpec`, 14 capability flags, `validate_config`,
  `sync_lookahead_frames`, dynamic sample resources, transport info, zero-allocation `ProcessBlock`,
  `catch_unwind`-guarded `export_plugin!` / `declare_plugin_entry!`, and `manifest_json_from_meta`).
  See `crates/example-drums` for a complete `#![forbid(unsafe_code)]` reference plugin.

- **`oxitone-oxp` (`crates/oxp`, re-exported as `oxitone::oxp`) — OXP Packaging & Resolution SDK**:
  Reads, verifies, and writes single-plugin `.oxp` packages in both custom `OXP1` solid binary and
  isomorphic directory bundle formats (`OxpBuilder`, `OxpPackage`, `inspect_oxp`, atomic binary cache
  extraction, project-local + global resolver, and `.d.ts` type generation).

- **`oxitone-oxp-builtin` (`crates/oxp-builtin`) — Standalone Built-in Exporter**:
  Compiles any individual first-party Oxitone plugin (`OXITONE_OXP_PLUGIN_ID=<id>`) into an
  independent single-plugin Plugin ABI cdylib ready for `oxitone oxp pack`. See [OXP & Plugin ABI](oxp.md).
