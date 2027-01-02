# Changelog

All notable changes to Oxitone are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
conventional commits (`type(scope): description`).

## [Unreleased]

### Added

- Use several versions of one plugin in the same project. Finished tracks keep the version they were
  made with while others move to a new one. Declare a list of versions in `oxitone.json`, name one
  in code with `instrumentPlugin("id@version")`, or assign it in the DAW.
- Mix one track down to an audio file with `project.mixdownTrack()`, `oxitone render --track`, or the
  export arrow on a track header in the DAW. Play the file on the same bus and switch the track off
  to save CPU.
- Bounce a track in place from its header in the DAW. One click renders the track, adds the audio on
  the same bus and switches the original off. Undo reverses it in one step.
- Pass `sourceOffsetBeats` when placing a sample clip. Setting it, even to 0, keeps the musical length
  of a stretched sample while `durationBeats` only cuts it.
- `project.tempoSpan(startBeat, endBeat)` returns the elapsed seconds and BPM range between two
  beats, including tempo automation.
- Read the effective sample rate and, where applicable, PCM depth and dither
  or target bitrate in each export file report. The DAW shows the last
  master's settings alongside its pre-encode levels.
- Check final file levels from the workspace with `pnpm check:delivery [--ceiling dBTP] files...`
  using FFmpeg and ffprobe. The DAW labels its existing export readings as pre-encode levels.
- Web sample imports accept files larger than 64 MiB, including long float WAVs.
  Each file can use up to 256 MiB plus the 44-byte header, subject to Wasm memory limits.
- Select `{ buffering: "playback" }` on a Web Audio session update for a longer
  render queue during continuous playback. Interactive updates keep the usual latency.
- Press ⌘K in the DAW to search commands, views, tracks, inserts and markers, or to add an
  effect to the selected mixer strip.
- Bundled devices have their own faceplates, knobs and colors, with live output meters.
  Instruments show the notes playing on a keybed. Compressors and limiters have a needle
  meter, and the saturators have glowing valves.

### Changed

- Errors in the DAW take one row below the title bar. **Show all** opens longer messages.
- The Code panel no longer has a strip along the bottom. **Show error** is now in the error message
  below the title bar and opens Code if it is closed. Delete a module with the bin button beside **+**.
- FLAC now keeps the render sample rate, including rates above 96 kHz, for both
  masters and stems. Choose an explicit render rate for players with a lower
  limit. The new streaming encoder changes FLAC file hashes. WAV and FLAC
  share the same 16-bit and 24-bit quantization. FLAC reports now include
  `flacStreamableSubset`. The DAW recommends WAV for Mac playback when
  a custom sample rate cannot be stored directly in the FLAC frame header.
- Web WAV rendering now takes `bitDepth: "float32"` instead of `32` and
  `dither: "tpdf" | "none"` in place of `true | false`. The defaults are unchanged.
  Web imports report the same source and channel metadata as native inspection.
- Share variable-rate filter weights between synchronized stereo channels and pack
  the half-band filter history by phase. The default Wasm builds use SIMD128
  for variable-rate sinc interpolation. Adjacent samples accumulate in double
  precision with the same summation order as the scalar version.
  Set `OXITONE_WASM_SIMD=0` for a scalar build.
- Bus, send, sidechain and master sums use double precision. Plugin and audio buffers remain
  float32. Fixed-rate converters share precomputed filter weights between channels.
- The VST3 workbench follows the project sample rate and block size. The export dialog
  remembers WAV and FLAC bit depths separately.
- Generated mixes and separated stems use float32 WAV at their delivery rate.
- A channel whose tracks are all switched off no longer runs its instrument and effects. Muted
  tracks keep running.
- `oxitone oxp install` keeps an installed version when it adds another one. Switching a slot to
  another version of its plugin keeps the settings that version accepts.
- Other versions of a built-in plugin can load from `.oxp` packages. The built-in version itself
  still cannot be replaced.
- The DAW has a new look in dark and light: rounded panels, clearer clips and track headers,
  a brighter playhead, and a redesigned mixer, title bar and welcome screen.
- The plugin library shows cards with each device's icon and purpose. Arrow keys move
  through the grid.
- Rework the _After the Horizon_ demo as a 120-bar song with 44 tracks. Drop I and the
  final chorus trade the hook with a new five-voice growl rack. Drop II is now a 16-bar
  cut-up between complextro and hard brostep. The kit, sub and master chain are simpler,
  and both drops sit about 4.5 dB above their builds. The master measures −9.9 LUFS.

### Fixed

- Follow tempo automation everywhere a project converts between beats and time:
  - `beatToSeconds`, `secondsToBeat` and `tempoAt` read the tempo lane, and `tempoAt` returns the
    value inside a tempo ramp. Moving, resizing, splitting or pasting clips on a track with its
    own tempo now lands on the intended beat.
  - Looped samples at native speed keep every repeat and their tail when the tempo changes
    inside the clip. Stretched and repitched clips with a trimmed start stay in time with the
    tempo under them, including after a seek.
  - Tempo jumps at the end of a project, or where one tempo clip ends and the next begins, no
    longer turn into a short ramp.
  - Wavetable LFO 3/4 and the arpeggiator keep their beat position at every block size.
  - VST3 automation recorded during a tempo ramp joins up without gaps, overlaps or running
    out of intervals early.
  - Generators receive the average tempo and real duration of the section, and their audio is
    fitted against the full tempo range.
  - In the DAW, sample waveforms line up with the grid, a playing loop stays on its beats after
    a tempo edit, and drag previews show the length a clip will have where it lands.
- Track stems keep automation clips that sit on other tracks. They used to render without them, so
  some stems change.
- Audio dropped on a track without a channel gets one. It used to be silent.
- Import FL Studio tempo automation at the tempo FL plays it:
  - Tempo clips use their MIN and MAX knobs and FL's 10 to 522 BPM control. A clip that plays at
    120 BPM in FL used to import at 141 BPM. Ramps stay linear in BPM.
  - Every tempo clip in the song is imported. Only the first automation channel was used before.
  - Songs driven by tempo clips start at the control's initial tempo instead of wherever the knob
    was when the project was saved.
- Import FL Studio automation curves for every target with their real shape. Clips with more than
  two points no longer turn into steps, curve modes and tension apply to the right segment and
  bend the right way, vertical jumps stay vertical, and MIN, MAX and trimmed starts are respected.
- Import FL Studio volumes at the level FL plays them. Volume automation was 4 dB too loud on mixer
  tracks at the default fader position and up to 6 dB on channels. Mixer faders below 0 dB came in
  too quiet, and channels at their default volume 3 dB too loud.
- Start trimmed FL Studio audio clips at the right place in the recording. They used to skip several
  times too much, often past the end, and played the wrong part or nothing.
- Import time-stretched and pitch-shifted FL Studio audio clips. They used to play at their original
  speed and pitch. Stretching follows tempo automation, and Resample mode changes the pitch with the
  speed. Clips stretched beyond 25–400% play at a changed pitch, with a warning.
- Import FL Studio mixer sends at the level FL plays them, including send automation. A send at 75%
  used to be 3.5 dB too loud. Sends boosted above 0 dB stop at 0 dB, with a warning.
- Import FL Studio root notes, which used to be ignored. Samplers get the root key, and the notes of
  synths are transposed to match. Many synth basses and leads came in one or two octaves off, and
  tuned samples a few semitones off.
- Import FL Studio 25 projects that failed with "unsupported FLP playlist items chunk length", and
  read their send levels. Silent default sends used to come in at full volume.
- Compile sample clips that start off the beat when their length or trimmed start comes from seconds.
  At an uneven tempo they could fail with "beat arithmetic overflowed". `beatsForSeconds` had the
  same problem.
- Keep the speed of a split or imported stretched clip when its left edge is dragged back to the start
  of the sample.
- Dragging the left edge of a clip in the DAW keeps its right edge in place.
- Remove the DC offset and most of the aliasing of the wavetable `asymmetric` warp. The
  offset sat as little as 2 dB below the note and thumped on attack and release. Patches
  that use this warp sound cleaner and sit centred; their renders change.
- Read bright wavetable cycles with eight points on low notes. Total error of a C2 saw drops
  from -53 dB to -93 dB, and C1 no longer loses 0.6 dB at 10 kHz. Renders of bright
  wavetable patches below about C5 change slightly.
- Move the pitch, filter, level and pan of the wavetable, additive and noise synths smoothly
  between control updates, without the previous steps every 32 samples. Vibrato, filter wobbles,
  glides and envelopes no longer add a faint buzz and follow their shape without a delay.
  Patches that modulate these controls render slightly differently.
- Extend the named wavetable banks and the pulse and rounded subs to the full range of the
  table. Notes below about C4 used to lose everything above their 128th harmonic, which is
  4.2 kHz at C1. Bright banks gain treble on bass notes; the level of the other harmonics
  stays the same.
- Play imported recordings accurately. Granular oscillators no longer add noise between the
  harmonics (-38 dB before, -98 dB now). Spectral oscillators keep the level and pitch of each
  partial, which were off by up to 4.6 dB and 3 cents. Extracted cycles keep their treble.
- Calculate clip tone and the drumkit tilt in double precision.
- Run `nonlinearFilter` and `warmth` at 4x instead of 2x. Hard-driven bright sounds alias
  24 to 46 dB less. Both effects cost more CPU and report 72 frames of latency instead of 48,
  which delay compensation absorbs. Projects that use them render differently.
- Raise the `tinRoof` wavetable preset by about 0.9 dB to match the rest of the preset bank.
- Prevent stack exhaustion during background DAW exports of projects with
  synthesizers. Voice slots are allocated together during preparation.
- Keep the original frame count in low-bitrate CBR MP3 exports and supply
  gapless timing for Core Audio. New CBR metadata changes MP3 file hashes.
- Verify the macOS AAC encoder's long-term average bitrate and quality
  after applying the nearest supported target. Fail on a configuration error.
- Count the Web Audio response timeout from the front of the queue so multiple
  slow sample imports do not terminate a responsive playback session.
- Avoid stalling native rendering for DSP helpers that never joined a batch.
  A late helper must claim the current batch before accessing its buffers.
- Allow a Web project to refer to identical ISO container bytes as both M4A
  and MP4, regardless of import order.
- Keep rendering Web Audio while importing samples. The browser checks the
  file in a temporary Worker and the player verifies its digest in small chunks.
- Honor AIFF channel layouts, preserve 6.1 ALAC routing and identify ADTS AAC
  behind ID3 tags. Reject incorrect compressed format declarations and incomplete
  Ogg audio. Check the size of the source planes and stereo mix during Wasm import.
- Restore stereo correctly for 32-bit FLAC, report ALAC source bit depth and trim
  AAC priming and padding in MP4 and M4A using the selected audio track's timing.
  Reimport affected files from the original source to refresh cached audio.
- Preserve low-rate stereo tones and the exact length of short Vorbis exports.
  Both the sample and project encoders now use oxivorbis. Ogg bytes and hashes
  change. Quality values from −0.2 to 0 map to oggenc −1 to 0.
- Reject projects whose prepared samples alone would exceed Wasm memory before
  changing the active graph. The Web demo restores the previous selection on failure.
- Balance the 97-tap oversampling filter phases for true-peak metering and restore
  at least 70 dB of image rejection at 44.1 kHz in the engine and Patina.
- Preserve the first frame during device rate conversion and route stereo to the preferred
  output channels. Reserve space for future parameter events before they reach the audio thread.
- Read valid PCM bits, speaker masks and float WAV/AIFF input consistently. Rebuild prepared
  samples after changes to the source, edits, musical length, rate or conversion quality.
- Keep transport and captured parameter positions aligned across sample rates. Replay host
  events in Wasm WAV exports. Scale browser buffering for higher sample rates and queue
  large blocks before the previous block drains.
- Count sub-tick render times in the first histogram bucket so a zero-duration measurement
  cannot panic in debug builds or inflate the maximum in release builds.
- Honor per-target stem bit depths and dither, including a single target, and disambiguate
  output names. Keep the full source-to-model rate ratio during Metal stem separation.
- Prevent VU needle windup and missed fuzzy matches in the command palette.
- Wasm WAV export reserves the whole file before rendering and frees the previous export
  first. Growing the buffer could exceed the 1 GiB limit on long songs and trap the engine.

## [0.1.2] - 2026-12-14

### Fixed

- New standalone projects explicitly disable esbuild's install script so
  pnpm 12 can install the CLI without a build approval prompt. Projects inside
  a pnpm workspace inherit the parent policy.
- File watching retries a disk read superseded by a local edit or save. Real
  conflicts still preserve the draft and require explicit resolution.
- Concurrent VST3 helpers no longer inherit each other's startup pipes,
  preventing an intermittent hang when rendering multiple plugin instances.

## [0.1.1] - 2026-12-14

### Added

- Run `oxitone init my-song` to create an editable TypeScript project in a
  new or empty directory. Render a trusted source entry to WAV or MIDI with
  the CLI's bundled SDK, even before installing local dependencies.
- The native macOS CLI imports FL Studio projects and ZIP archives, checks
  installed components with `doctor` and supports channel-aware upgrades.
  The GitHub release includes Apple Silicon and Intel archives and a VS Code extension.

### Changed

- Grouped CLI help by task and added an example for the first export.
- Updated the Preview editor and audio decoder. New AAC imports use Symphonia
  0.6's ADTS reader. Existing source records retain their decoder metadata.

### Fixed

- Project checks ignore global SDK caches while still resolving workspace dependencies.
- Preview retains its executable permissions when installed from npm.
- Opening an unsupported live VST3 editor returns a capability error before
  launching AppKit and leaves the processing session available.

## [0.1.0] - 2026-12-10

### Added

- **Unified Plugin ABI 1.0 & OXP 1.0 (Oxitone Plugin) standard**:
  - Migrated all 52 first-party built-in plugins (7 instruments, 40 effects, 5 DAW visualizers),
    `oxitone-plugin`, `oxitone-example-drums`, Wasm static integration, and C/Rust fixtures onto a
    single **Plugin ABI 1.0** (`oxitone_plugin_entry_v1`, `abiMajor = 1`, 14 capability bits,
    `validate_config`, `sync_lookahead_frames`, dynamic sample leases, `OxiTransportInfoV1`,
    `OxiResourceViewV1.source_sample_rate` and `loop_start`/`loop_end`, and 4096-parameter budget),
    removing all engine-side built-in ID special cases and pre-release internal ABI shims.
  - Added `crates/oxp-builtin` (`OXITONE_OXP_PLUGIN_ID=<id>` + `oxp-builtin-meta` metadata tool) and
    `pnpm build:oxp` (`scripts/build-oxp-plugins.mjs`) to incrementally build and package all 52
    first-party built-ins plus `example.drums` and `fixture.gain` (54 standalone `.oxp` packages),
    alongside end-to-end `loadBuiltins: false` plumbing (`EngineOptions`, `Project.withLoadBuiltins`,
    `oxitone.json` `plugins.loadBuiltins`, `PreviewSnapshotFrame`, GPUI Preview, and CLI render/inspect).
  - Designed and implemented the **OXP 1.0** single-plugin packaging standard in both Rust
    (`oxitone-oxp` / `oxitone::oxp`) and TypeScript (`@oxitone/oxp` / `oxitone/oxp`): custom `OXP1`
    solid binary container (`deflate` or 4 KiB page-aligned `store`, O(1) `oxp.json` reads, Header/TOC
    CRC32, per-entry and archive SHA-256, deflate-bomb & truncation protection, atomic extraction
    cache keyed by `binarySha256`) and isomorphic unpacked directory bundle (`*.oxp/`, zero-copy
    `dlopen`, symlink/special-file rejection, live tamper detection), lossless `convertOxp` /
    `convert_oxp` (solid ↔ bundle), preset/resource inspection (`listOxpPresets`, `readOxpPreset`,
    `readOxpResource`), declarative `oxp-pack.json` (`packOxpFromConfig`), and one-call host loader
    (`loadProjectOxpManifest`, `resolveProjectOxp`).
  - Added cross-architecture target resolution (`darwin-arm64`, `darwin-x86_64`, `darwin-universal`,
    `windows-x86_64`, `windows-arm64`, `linux-*-gnu/musl`, `wasm32-oxp`), Node.js-style project-local
    and global plugin discovery/resolution via `oxitone.json` (`plugins.policy`, `loadBuiltins`,
    `resolveGlobal`, `directories`, `dependencies` with SemVer 2.0.0 ranges, `scope`, `sha256`, and
    per-target locks), CLI commands (`oxitone oxp init|pack|convert|inspect|verify|list|install|typegen`),
    and typed authoring helpers (`plugin`, `instrumentPlugin`, `effectPlugin`, `.oxitone/plugins.d.ts`
    module augmentation).
  - Migrated `examples/drum-machine` (`Midnight Circuit`, 5 `.oxp` plugins) and
    `examples/after-the-horizon` (`After the Horizon`, 43 tracks, 24 buses, 112 bars, 26 standalone
    `.oxp` plugins) to execute purely through `.oxp` with `loadBuiltins: false` and verified bitwise
    WAV SHA-256 parity against embedded built-ins.
  - Integrated OXP 1.0 into `DAW <=> Code` and GPUI Preview: O(1) non-`dlopen` catalog discovery,
    isolated `plugin-worker` verification, atomic `song.ts` + `oxitone.json` transactions (shared
    Undo/Redo/Save without polluting `.ts` with binary paths or inline manifests), standalone `.ts`
    `withOxpRegistration` support, automatic bundled declarative UI (`ui/panel.json`) loading, and
    OXP source/path/format display in the GPUI Library inspector.

- Optimize Wasm engine and Web Audio packaging: add a dedicated `[profile.wasm-release]`
  (`opt-level = 3` on realtime DSP/render crates, `opt-level = "z"` on external dependencies
  and cold control/decode crates, fat LTO, `panic = "abort"`, symbol stripping, path
  remapping, and automatic Binaryen `wasm-opt -Os`), deduplicate `OnceLock<PluginDescriptor>`
  and cold control-plane `slice::sort` monomorphizations, add Cargo feature pruning across
  `samples`/`mixer`/`instruments`/`render`/`wasm` to ship both `oxitone.wasm` (full,
  2.60 MiB raw / 1.02 MiB gzip / 788 KiB br) and `oxitone-lite.wasm` (realtime player,
  1.42 MiB raw / 526 KiB gzip / 403 KiB br), decouple the Web Audio Worker from Zod via a
  schema-free `WasmRuntime` bridge (`worker.js` 914 KiB -> 7.7 KiB), and enable minification
  and chunk splitting for the web example.

- Multisampler regions take an optional `tuneCents` (−100…100, as SFZ `tune`): a positive value
  raises the pitch of that region's recording. Rust and TypeScript validate the range and the
  JSON schema lists the field. Regions without it serialize as before.

- Replace the Steinway B of the melodic dubstep demo with the CC BY 4.0 Headroom Yamaha C3,
  heard through its close and hall microphone pairs and playing all five recorded dynamics.
  Each piano track drives one channel per pair. Each pair is levelled per recorded root, and
  one shared trim per root, fitted on the sum because the pairs comb-filter each other, puts
  every dynamic on its target level. A velocity curve puts the hands on the middle dynamics
  and the melody on the two loudest. Every root is tuned back to A = 440 Hz (the recordings
  run 2 cents flat to 13 cents sharp), recordings are cut to 6 s with a fade, the bridge and
  intro chords strike on the bar line with the pluck, and the piano sends more to both
  reverbs. The demo now credits the piano under CC BY 4.0.

- DAW code editor docked beside the arrangement (⌘E, titlebar `</>`): gpui-component's
  tree-sitter editor with TypeScript highlighting themed from the app palette. Typing is
  submitted as Document `code` drafts and DAW edits flow back as minimal buffer edits,
  with an explicit keep-mine/use-DAW conflict choice; ⌘S saves once local text is
  accepted. DocumentView now reports the project `entry` file.

- Rework the melodic dubstep demo as a 112-bar, 150 BPM sample project with 39 tracks:
  an opening pluck and piano reply, two builds with riser, snare roll and vocal calls,
  a hook drop, a bass phrase for three growl voices, a final chorus with octave lead,
  arpeggio and ride, and a piano and cello bridge. The mix adds a drum group bus,
  kick-keyed bass compression and a clipper-and-maximizer master. One file per topic
  (form, harmony, patches, buses, automation) documents the SDK. Offline checks cover
  loudness, true peak, every section, the pre-drop gaps and five stem excerpts.

- Replace the hats, ghost strokes and piano of the melodic dubstep demo with better
  recordings. Hats, ghost strokes and a side stick now come from the multi-velocity rock
  kit, a hand-percussion kit adds tambourine, bongos, congas and maracas on a new
  percussion bus, and the hats get their own low-pass lane and sit 5 dB lower. The piano
  moves from Salamander to the CC0 Steinway B soundpack, registers only the dynamics it
  plays, sends twice as much to the long hall and keeps a wider stereo image. The demo
  no longer ships its own piano downloader. The Wasm render needs 717 MB instead of 920 MB.

- Smooth the entries and exits of the melodic dubstep demo. The kit opens and closes
  through an automated low-pass on kick, snare and fills, the hat fader, the group fader
  and a hall send, and a receding groove with a crash follows Drop I. A second, longer
  reverb carries the piano, strings and pluck and receives the last chord of each drop.
  The bridge piano writes its sustain pedal into note lengths and stays in one recorded
  dynamic layer. The pluck and lead respond to velocity, ducking depth follows the hit
  that causes it, and the top octaves of the drops are lower.

- `modern-edm-kit` soundpack: 28 processed electronic drum one-shots from the
  public-domain uzu-drumkit collection (Unlicense), mapped to General MIDI keys with
  two-sample velocity splits for snare, clap and closed hat. `drumKit()` accepts the
  styles `edm` and `modern`, and the catalog reports the `Unlicense` license.

- Rework how the melodic dubstep demo leaves a drop, and its break. A drop ends on the
  downbeat of the next section with a full fill, one kick, two crashes and a chord sent
  to the hall, and the piano takes over on that bar line. The break piano is rewritten on
  the eighth-note grid with the bass on every bar line, a kick on the downbeats and hats
  on beats two and four lead into the second build, and the piano plays the hook over the
  returning groove. The piano loads the medium and hard dynamics of the Steinway B behind
  an equalizer, compressor and limiter. The kick, sampled snare, clap, hats, toms, rim
  click, ride and a crash layer come from the new EDM kit, with kick and snare tuned to
  the key.

- Recorded `softPiano`/`grandPiano` bank helpers, backed by the existing Rust
  multisampler. The demo uses separate two-handed piano performances in its quieter
  sections.

- Global checkout CLI installation with `pnpm install:cli`, and `oxitone build`
  for a single ESM project artifact. Preview now executes bundled code, preserving
  source-relative assets and external SDK resolution, with last-good error recovery.

- Add production effects for the lead's phrase delay throws, drum room, buses and master.
  Offline checks cover musical contrast, transient crest, mono bass and full native/Wasm
  PCM parity; `song-profile` measures the actual graph without opening audio devices.

- Wavetable morph targets/position, organ/glass cycles, unison start phase/spread,
  sine sub/noise layers and a note-triggered LFO with pitch/filter/position/amp routes.
  Native DSP keeps fixed voice state; neutral defaults preserve existing patches.
- Descriptor-bound oscillator, filter-response, LFO-curve and modulation-route UI
  components, with compact native synth pages and display-only 2D/3D wave switching.
  Full-length demos now develop eight-bar hooks, richer synth layers and a distinct
  second dubstep drop with countermelody and a tonic ending.

- Three-minute melodic dubstep composition with layered supersaws, FM/formant bass,
  independent mono Sub, electronic drums, filtered/ducked returns and master processing.
  Retired the lofi demo; recorded piano preparation is available for the revised intro/break.
- Independent A/B and Sub octave controls (−4…4), six Sub waves, A/B levels, three
  eight-frame banks, warps, FM/ring, curved envelopes, two LFOs and an eight-slot matrix.
  Preview exposes these source controls and visualizes Sub and prepared bank cycles.
- Four-mode 4× distortion, three-band upward/downward dynamics, ping-pong delay,
  feedback highpass and wet ducking; corrected the delay's stereo time smoother.
- Full-song audio arrangement stays independent of MIDI channel allocation; only
  the export snapshot assigns shared channels. Added a 17-track native regression.
- Preview panel smoke labels deliberate failure injections and saves raw logs while
  retaining nonzero exits for real failures. Native/drum tests prepare plugin binaries
  asynchronously outside functional timeouts, avoiding compiler stalls and Cargo lock waits.
  Workspace tests run packages in order, and core bounds native/file integration work
  without launching concurrent test-file workers.
- `multisampler()` authoring and native `oxitone.multisampler`: 1–256 disjoint key/
  velocity regions, per-region tuning/gain and shared ADSR/transpose/loop controls.
  Region lookup and 32 voices prepare off-thread; rendering, stealing and seek are
  allocation-free. Includes bank save/load audio parity and a 39-region benchmark.

- Native plugin panels via `Project.registerPluginUi`: versioned descriptor-bound
  pages, groups, knobs, faders, choices and source ADSR diagrams for built-ins and dylibs.
  Every effect keeps host Mix/bypass visible; compact Inspect rows retain full metadata.
  UI-only watch changes reuse audio instances, while invalid code keeps the last valid
  UI/audio and invalid layouts fall back locally. Includes real multiwindow recovery smoke.
- Unified `oxitone` authoring/sample/native exports, with the low-level facade now
  named `@oxitone/native`. Project/Session register dynamic plugins; native descriptor
  metadata supports validated instrument/effect/Channel presets with portable assets.
- GPUI read-only preview: arrangement, piano roll, channel rack/mixer, routes/meters,
  waveform/spectrum/stereo scopes and transport. `oxitone preview` watches ESM source
  dependencies and swaps native graphs, preserving the last valid graph on errors.
  Includes bounded IPC, headless integration tests and an unsigned macOS app build.
- Opt-in preallocated render telemetry with native note echoes and peak/RMS; FFT and
  scope true-peak analysis stay on the UI thread. PCM parity and zero-allocation tests
  plus a focused baseline/telemetry benchmark cover the realtime change.
- Public engine-policy and `one-pole` smoothing spellings now round-trip correctly
  through Rust; old camelCase values remain accepted during native decoding.

- macOS CI for Apple Silicon and Intel: frozen installs, native/SDK/example builds,
  schema drift checks, tests and focused benchmarks with a virtual CoreAudio output.
- Executable offline synth/sample-slice example with WAV/MIDI export and verified
  portable project restoration, plus getting-started, API, migration and CI guides.
- CLI render/export-midi accept portable project directories and standard manifests.
  Snapshot assets resolve relative to the input file; failures emit JSON diagnostics.

- Built-in `wavetable`, `sampler` and `slicer` authoring helpers with typed controls,
  native defaults, exact slice markers and editable Channel instrument references.
- Slicer repitch follows the effective Project tempo map/lane for active and new
  voices, using declared musical length or the initial effective BPM as its reference.
  Invalid modes/ranges and writes to the reserved tempo factor fail before playback.

- Explicit normalized sample caching via `importSample(path, { cacheDir })` and
  native `cacheSample`: Rust publishes immutable, content-addressed float32 WAVs
  with original sample rate, decoded PCM and forward loops. Source hashes, format,
  decoder and channel provenance now persist through project save/load and native
  snapshots. Corrupt cache files are rejected; interrupted writes are cleaned up.

- Atomic portable project save/load through Project.save and snapshot file helpers:
  versioned canonical manifests, content-addressed source assets, SHA-256 verification,
  fsync and atomic publication. Directory moves preserve native render output; load
  returns a snapshot and asset base. Explicit import-time caching is available separately.
- `Project.fromSnapshot` and `Project.load` restore editable builders and retain the
  resource directory for compile/render/save. Exact beats, note IDs/order, plugin state,
  routes and optional defaults survive round-trips; new entities avoid restored IDs.
  `revisionBigInt` preserves the full u64 range and exhausted revisions reject edits.
  Loaded Patterns remain accessible, and PatternClip exposes an editable duration.
- Graph compilation accepts assetBaseDir; Sessions retain it for updates and offline
  rendering, so saved projects can use relative sample URIs for playback as well.

- `Session.update()` recompiles on the same engine and preserves the previous compiled
  snapshot on rejection. Project.play refreshes changed revisions; Session exports use
  its compiled snapshot. Disposal is idempotent and clears the Project's active session.
- Session/Project transport supports bar+beat, stable marker IDs, seconds and frame(s).
  Rust resolves timecodes at the actual engine rate; pre-play graph updates preserve the
  transport cursor and state. Invalid/conflicting positions leave the graph usable.

- Independent Track tempo authoring with a shared Rust local-to-project clock for
  pattern scheduling, MIDI ticks, sample windows and timeline bounds. Sample repitch
  and stretch follow the local BPM; fitToContent respects the same static override.
  Golden tests cover tempo steps/ramps/lanes, loop/last clipping, actual MIDI replay
  timing and allocation-free sample reset/seek. Default Track clocks remain unchanged.

- `@oxitone/samples#importSample` and the versioned native `inspectSample` command:
  Rust reads, identifies, hashes and decodes local audio on the control thread, returning
  lossless dimensions and source/decoder provenance without exposing PCM. Descriptors
  work with `Project.addSample`, absolute paths or explicit relative asset bases. Tests
  cover audible deterministic WAV, SRC/trim, downmix, AAC/M4A and changed/missing assets.
  Import is synchronous and read-only; disk cache and project persistence remain pending.

- Track authoring exposes validated `enabled` and `midiChannel`, with native MIDI
  export coverage and rejection of Channel objects owned by another Project.

- M2 TypeScript sample authoring: immutable `Sample` references, `SampleClip`
  placement with `off`/`stretch`/`repitch`, loop/gain/pan/rate controls, and
  `fitBeats`/`fitBars`/`fitToContent` helpers wired into validated snapshots.

- TypeScript mixer authoring: editable Master and mixer buses, channel routing,
  pre/post-fader and sidechain sends, bus/send automation, Channel insert chains,
  swing/mute/solo, and defensive snapshots with revision-aware setters. Existing
  protocol 1.0 and Rust DSP are reused; native WAV tests cover inserts and routing.

- M5 dynamic plugins: typed per-engine registration, SHA-256/signature and
  manifest validation, owned C ABI instances, mono/stereo adaptation, fault
  muting and diagnostics. Includes the public C header, C/Rust conformance
  fixtures, native WAV integration tests and a focused adapter benchmark.
- Realtime graph/device-chain replacement now defers destruction to the
  control thread. Full command queues return errors, shutdown is independent
  of queue capacity, and incompatible live graph configurations are rejected.
- Rust plugin descriptors now own ID/version strings and borrow metadata
  from factories; dynamic metadata no longer requires leaking allocations.
  Reset is explicitly realtime-safe; create/prepare expose fallible methods.

- M5 foundation: `@oxitone/cli` provides `render`, `export-midi`, and
  `doctor` commands using the same validated native facade as applications.
- M4 transport loop regions are now part of the versioned transport command
  and TypeScript `Session.play` API, using exclusive sample-frame bounds.
- M5 ABI foundation: added the repr(C) plugin descriptor/parameter boundary
  with ABI-major and manifest validation tests.

- M0 engineering baseline: pnpm + Cargo workspaces, versioned protocol
  (`protocolVersion` 1.0), stable ID rules, error codes, N-API smoke test.
- M0 protocol contract layer: `@oxitone/protocol` (zod wire schemas, canonical
  JSON codec, pcg32-v1/hash64-v1, stable error codes, `OxitoneError`),
  `oxitone-core` wire types/codecs, `schemas/` JSON Schemas and canonical
  fixtures with TS↔Rust byte-exact round-trip tests.
- M1: Project/Track/Pattern/PatternClip/Note authoring models, tempo map with
  step/linear/exponential curves, time-signature map, deterministic SMF Type 1
  MIDI export (`oxitone-render::midi`, `@oxitone/midi`) with channel
  allocation/`MidiChannelLimit` and tempo resampling; byte-identical golden.
- M1: `Chord`/`Arp` pure authoring helpers and the fluent clip API
  (`track.pattern(p).at(...).loop(n).last(...)`) in `@oxitone/core`.
- M2: `oxitone-dsp` realtime-safe primitives — mip wavetable oscillators,
  ADSR, preallocated voice pool (quietest-then-oldest steal), equal-power
  gain/pan, RBJ biquads (f64 coefficients/state variants), windowed-sinc
  polyphase resampler (>100 dB SNR), `wsola-v1` time stretcher, TPDF dither,
  meters, FTZ/DAZ helpers.
- M2: `oxitone-samples` WAV/AIFF native decode, FLAC/MP3/MP4/M4A offline decode
  via symphonia, non-destructive edit baking (trim/level/normalize/fades),
  SRC, prepared-sample cache; `SampleFormatUnsupported` error code.
- M2: Plugin ABI v1 Rust trait, descriptors and static registry in
  `oxitone-graph`; built-in instruments `oxitone.wavetable`, `oxitone.sampler`,
  `oxitone.slicer` (marker/grid/`onset-v1` slicing, oneshot/gate, per-slice
  overrides) as statically linked ABI plugins.
- M2/M3: snapshot validator (IDs, dangling refs, ranges, plugin parameters,
  slicer state schema, automation targets, mixer DAG with full cycle reports)
  and `compile_plan` producing an immutable `RenderPlan`.
- M3: `oxitone-mixer` buses with pre/post-fader sends, sidechain detector
  routing, graph-wide PDC, meters with Master true-peak; 12 built-in effects
  (EQ, Limit, Clipper, Filter, Phaser, Reverb, Compressor with sidechain,
  beat-synced Delay, Gate, Chorus, Saturator, Utility) with oversampling and
  latency reporting for nonlinear stages.
- M3: automation end-to-end — `@oxitone/core` `AutomationNamespace` builders,
  Rust evaluator in `oxitone-transport` (gate/wave/curve/chance pcg32-v1 with
  absolute/restart phases, combinators, discontinuity-accurate segments),
  tempo lane baking to piecewise-linear BPM tables; golden vectors per
  `07-automation-spec.md` §7.
- M3: offline rendering — `RenderGraph` block renderer with SampleClip players
  (`tempoSync` off/stretch/repitch), channel inserts with automatable
  mix/bypass, metronome, WAV export (float32/16/24-bit with TPDF dither),
  stem export, single-pass loudness report (peak/true-peak/EBU R128 LUFS) and
  `graphLatencyFrames`; block-size parity golden tests.
- M3: N-API commands `renderWav`, `enqueueTransport`, `setParameter`,
  `exportMidi`, `listOutputDevices`, `getOutputLatency` (device calls return
  `DeviceUnavailable` until M4); `oxitone` facade and `Session` API in
  `@oxitone/core`; TS end-to-end tests against the real native binding.
- `oxitone-bench` criterion suite (compile/transport/automation/dsp incl.
  denormal corpus/mixer/render-offline) with JSON baseline archiving to
  `benchmarks/results/`.
- M4: `oxitone-io-macos` CoreAudio HAL output over
  `AudioDeviceCreateIOProcID` (input scope never touched; no AudioQueue/
  AVAudioEngine) — device enumeration with UIDs, nominal-rate negotiation
  (`adapt-device` with system-wide rate set, resample fallback), buffer
  frame size negotiation (target 128, floor 64, diagnostic fallback), f32
  stream-format setup (interleaved preferred, planar copy supported), and
  property listeners (default-device change, removal, nominal rate, buffer
  size) that only forward events to the monitor thread.
- M4: render-ahead realtime engine in `oxitone-render::realtime` — SPSC
  frame ring (`max(renderAheadBlocks, ceil((deviceBuffer+deviceLatency)/
blockSize))`), dedicated time-constraint render worker (FTZ/DAZ, no
  shared locks with the control thread, `park/unpark` wakeup), polyphase
  device-rate resampling with group-delay accounting, stereo→device layout
  conversion (mono downmix, N-channel zero-fill), `latencyMode: 'direct'`
  with sample-accurate parity tests and automatic buffered fallback.
- M4: transport realtime semantics — play/pause/stop/seek take effect at
  the ring horizon via a lock-free command queue (seek flushes voices);
  underruns output silence, increment `xruns`, keep the transport running
  and emit a diagnostic attributed to the busiest channel; device hot-swap
  rebuilds the chain on the monitor thread (`follow-default`) or pauses
  (`pause`), with `DeviceUnavailable` when no device remains.
- M4: diagnostics per 05 — atomic `blocks`/`deadlineMisses`/`xruns`/
  `nanBlocks`/`queueDrops`, worker `engineLoad` EMA, log2 block-time
  histogram (p50/p95/p99/max), `PerformanceWarning` after 3 consecutive
  deadline misses; N-API `getDiagnostics`, real `listOutputDevices`, and
  `getOutputLatency(engineId)` with the ring/resampler/deviceBuffer/
  safetyOffset/deviceLatency breakdown (project-rate frames + seconds).
- M4: `Session.outputLatency()`/`Session.diagnostics()` in `@oxitone/core`;
  `EngineDiagnostics` wire schema in `@oxitone/protocol`.

### Changed

- Revalidate the melodic dubstep demo against the edited soundpacks and the unity-centre
  balance law. Each fader takes back the 3 dB that a centred stage used to lose, and a panned
  channel the equal-power gain of its louder side. The master no longer adds 3 dB of its own,
  and the master ceilings sit 0.83 dB lower for the smaller reconstruction margin of the
  limiter and maximizer. The pianos now apply the edits their soundpacks give each recording,
  and each microphone pair's trims take the soundpack's new levelling back off. Faders restore
  the strings, guitar and kit pieces whose recordings changed level. Every channel and bus
  measures within 0.1 dB of the previous mix, and every section within 0.03 dB.

- Stage the gains of the melodic dubstep demo. Every instrument channel now peaks at −6 dBTP
  or below and every bus at −4.5 dBTP or below. The buses sum to −6.3 dBTP before the master,
  where three channels and the sum used to pass full scale. Input trims keep each bus's
  compressors, clippers and limiters at the level they were tuned for. The chord, lead and
  string groups gain compressors. The master no longer clips: a glue compressor, a maximizer
  fitted to −10 LUFS and a limiter that keeps the export under −1 dBTP replace the hard
  clipper and the crossover imager. In Drop I the distortion residue falls from −11 to
  −35 dB. The growl bus ends in a maximizer, because its old limiter detected the kick
  sidechain instead of the growls.

- Raise the sound quality of the engine for every project. The reverb is now an eight-line
  feedback delay network with input diffusion, drifting line lengths and one decay time per
  frequency: its tail is dense within a tenth of a second, a mono source returns two
  unrelated channels, and its strongest resonances stand 14 dB above their surroundings
  instead of 22 to 43 dB. Parameters, defaults and level are unchanged. The limiter and the
  maximizer ramp every gain reduction in over their lookahead instead of stepping, which
  lowers the grit around a quiet tone under loud bass by 6 to 8 dB. The oversampling filter
  of the clipper, saturator, limiter and maximizer is flat to 20 kHz and rejects what would
  fold back by 64 dB. Wavetable mip levels are a third of an octave apart, so a saw keeps its
  harmonics to 18 kHz or higher at every pitch where it used to stop at 12 to 14 kHz.
  Filter `resonance: 0` of the wavetable and noise synths is a Butterworth response with no
  loss below the cutoff; patches that relied on the earlier droop sound slightly brighter.
- Rebalance the melodic dubstep demo for a cleaner, brighter and wider master. Peaks are held
  on the drum, chord, lead and bass buses, the master maximizer runs without character,
  synth filters and hall sends are opened, the lead is spread, reverb returns keep their
  natural width and the piano bus has an exciter. The master's distortion residue in Drop I
  falls from −21.7 to −27.0 dB and the export measures −10.12 LUFS (0.75 LU quieter).

- Playlist clip titles slide along a clip whose start is scrolled out of view, like
  FL Studio's "Keep labels on screen", so long Pattern clips stay identifiable.
- Looped Pattern clips mark each Pattern repeat with a faint line under the notes once a
  repeat is at least 16 px wide.

- Preview design system: `ui_tokens` defines the type scale, radii, spacing, control
  heights and three elevation levels, and the hand-written UI now uses them instead of
  18 font sizes and 9 radii. A tertiary `faint` text level was added. Arrangement,
  Piano roll and Mixer share one panel title bar; dialogs share a modal shell.

- Piano notes get a solid onset mark, a top highlight in dark mode and labels whose ink
  follows the velocity-blended fill. Out-of-range time (past the Pattern length, after the
  song end, below the last track) is dimmed and hatched, and empty Patterns show a hint.
  `on_color` ink is pure black, so text on any colored fill reaches 4.5:1.

- Preview/DAW visual refresh: layered graphite/cloud surfaces, SF Pro with tabular
  figures, an 8-color Track palette, a grouped titlebar transport with loop toggle,
  bar.beat.tick/time display and tempo/meter readout. The Playlist ruler follows the
  meter map with bar banding, marker flags, loop brace and cue/playhead heads; clips use
  solid contrast-checked headers. The piano roll draws a proportional keyboard, Track-
  colored notes, bar.beat ruler, out-of-Pattern shading and a matching velocity lane;
  Mixer strips gain filled fader slots, value-arc pan knobs and blue/yellow mute/solo.
- Mixer strips carry a height-fitted rack: instrument and insert slots that open, bypass,
  replace, remove and add effects through the existing Document transactions, plus
  navigable sends and an output route chip. Diagnostics show a plain-language title,
  readable message, code/path chips and copy; the status bar opens a session popover
  with document revisions and audio-engine health.
- Mixer insert management follows FL Studio's slot panel and Ableton's device chain:
  Chain shows the instrument source and numbered inserts with power, wet/dry and a slot
  menu (Open, Replace, Bypass, Move up/down, Remove), shared with the strip rack. Inserts
  reorder by drag within their chain as one `effectOrder` edit; right-click no longer
  replaces immediately and the hover × is replaced by the menu.
- Insert wet/dry is a knob (vertical drag, Shift fine, double-click 100%) whose menu can
  **Create automation clip**: one `automateParameter` edit adds a Track, a typed
  `host.param("mix")` Playlist lane with a flat curve and its clip, written as editable
  builders, then opens the Automation editor. Automated knobs are gold. Strips separate the
  instrument source, an FX well and sends, are 100 px wide, and wrap long effect names onto
  two lines; Chain uses SOURCE/INSERTS cards on one aligned column grid.
- Drag plugins from the Library onto the Mixer: an effect appends to the strip or Chain
  it is dropped on, or replaces the insert under the pointer; an instrument replaces a
  channel's source. Each drop is one `assignPlugin` edit, the same as the picker.

### Fixed

- Wavetable oscillators with more than eight unison voices: the per-voice Nyquist mask
  was eight bits wide for sixteen voices, which overflowed in debug builds and aliased
  mask bits in release builds.
- DAW note copies (Shift-drag, ⌘D, paste) keep release velocity, chance, chord voice
  and tags; edits of existing notes only restate optional attributes that changed.
- Track rows, row moves, Track colors and Mixer strip order follow the source builder
  order in DAW mode instead of the canonical ID order, which diverged once projects
  passed 35 generated entities.
- Typed plugin parameter and insert-mix values are clamped to the control range on
  Enter, matching the step buttons.

- DAW source sync: Playlist/project transactions that allocate several clips, tracks or
  lanes match new identities by builder order instead of canonical ID order, so long brush
  strokes and batch duplicates are no longer rejected as out-of-scope. Repeated automation
  drawing on the Free (1/960) grid reduces to one `replaceRange` wrapper by comparing wire
  rationals. A schema-invalid GUI document request now receives a correlated rejection
  instead of closing the viewer connection and discarding unsaved drafts.
- Sampler/Slicer seek resets the envelope as well as the sample reader, so replay
  starts with the same attack and produces identical samples without allocating.
- Instrument parameter staging covers the complete descriptor, coalesces same-frame
  changes and preserves initial/host/automation priority beyond 64 parameters.

- Sample fitting now integrates the effective Rust clock across tempo steps, ramps and
  looped/held tempo lanes. `Project.beatsForSeconds` exposes the same read-only conversion.
  Content-derived clip lengths account for trim; repitch fits the final duration and
  pre-rolls at the known initial rate without shifting later onsets. WSOLA resets retain
  buffers and are checked for zero allocation/deallocation and exact replay.
- Tempo lane baking applies loop/lastBeat, repeats source discontinuities and rejects
  excessive grid horizons before allocation. The private workspace root is now named
  `oxitone-workspace`, fixing native/core dependency ordering on first builds.

- Added playback baselines for reset and the first sample block:
  repitch reset 97.05 µs and WSOLA reset 311.65 µs at 48 kHz/128 frames on Apple M4.

- Sample authoring accepts positive u64 bigint frames, rejects unsafe number frames,
  honors explicit IDs, and validates trim relationships and positive musical lengths.
  Failed sample/clip construction does not register an entity or bump revision; drafts
  can retry. `fitBars` retains the full starting-signature length at nonzero beat offsets;
  `fitToContent` uses trimmed frames when no musical length is declared.

### Performance

- The Wasm engine keeps imported samples encoded and decodes one only when its prepared
  cache has no segment for the asset, edit and engine rate, then frees the PCM. A compiled
  project holds one float copy per sample instead of two: the melodic dubstep demo needs
  620 MB instead of 906 MB, which had trapped its full-song render under the 1 GiB limit.

- Smoother Preview arrangement scrolling. The Playlist only builds rows, track headers and
  clips near the viewport (offscreen rows become same-height spacers; row bounds for drag,
  marquee and drops are still registered for every Track), caches placements, the project
  end and automation curve samples per accepted revision, and paints the lane grid, ruler
  and each clip inside one GPUI paint layer so primitives skip the per-quad overlap search.
  Pattern clips draw from one cached preview per Pattern (per-pitch intervals with coarser
  levels for zoomed-out views) and walk only the repeats inside the visible part of the
  clip, so long Patterns and long loops cost their visible pixels and moving or resizing a
  clip rebuilds nothing. New `benchmarks/playlist-scroll.mjs [--long]` (Apple M5 Max):
  32 Tracks/1348 clips release redraw mean 67.6 → 16.9 ms fitted and 30.4 → 6.4 ms at
  16 px/beat (debug 724 → 130 ms, 252 → 42 ms); long Patterns at 16 px/beat in debug
  38 → 20 ms. The piano roll paints its grid, velocity lane and each note inside GPUI
  paint layers and moves each frame's notes into paint instead of cloning them twice: a
  4096-note Pattern scrolls at 4.77 → 3.91 ms (debug 27.3 → 23.6 ms), and 16384 notes cost
  about the same (4.5 ms). Results in `benchmarks/results/2026-11-29-playlist-scroll.json`.

- Added a focused file inspection benchmark (read/hash/decode/disposal): 48 kHz stereo
  PCM16 1 s and float32 10 s. Apple M4 measurements and limitations are archived in
  `benchmarks/results/2026-09-06-sample-import.json`; no audio callback code changed.

- M4 realtime validation (Apple M4, 48 kHz/128, 8-track synth + FX
  workload, release build): 10-minute device soak with 0 xruns and worker
  p99 well under the 70%-of-deadline budget; jitter-injection soak (worker
  preemption bursts, average load < 70%) with 0 underruns. Records in
  `benchmarks/results/2026-09-05-m4-*.json`.
- Offline render ratio for `render/offline/render_wav_8tracks_20s` raised from
  ≈6.4x to ≈22x realtime (Apple M4 baseline): wavetable mip tables are built
  once per sample rate and shared across instances (compile of the bench
  project 902 ms → <1 ms warm / ~115 ms cold), the 2x oversampler stages use
  block-based polyphase history instead of per-sample register shifts
  (bit-identical output), the true-peak meter evaluates the two cascaded
  stages as one composite 4x polyphase bank (16.1 µs → 3.3 µs per 128-frame
  stereo block, values within float tolerance), EQ bands process the paired
  left/right `BiquadF64` recurrences interleaved in one loop (bit-identical),
  and the export K-weighting meter folds both channels in a single pass.
  Exported WAV bytes are unchanged.

### Known gaps (tracked for later milestones)

- Per-node plugin deadline watchdog, native platform publication, release
  signing/notarization, GPUI preview and full release endurance gates remain.
  In-process native plugins are trusted code, with no crash/hang isolation.
- The historical M4 soak used a finite timeline without looping; its long
  idle portion does not establish sustained active-DSP performance. The
  harness now loops content, and fresh sustained-load release evidence is
  still required.
