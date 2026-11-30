# Changelog

All notable changes to Oxitone are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
conventional commits (`type(scope): description`).

## [Unreleased]

### Added

- DAW code editor docked beside the arrangement (⌘E, titlebar `</>`): gpui-component's
  tree-sitter editor with TypeScript highlighting themed from the app palette. Typing is
  submitted as Document `code` drafts and DAW edits flow back as minimal buffer edits,
  with an explicit keep-mine/use-DAW conflict choice; ⌘S saves once local text is
  accepted. DocumentView now reports the project `entry` file.

- Rework the melodic dubstep build/drop into 36 tracks: layered kick/snare bodies
  and attacks, sustained snare tail/claps, ride/shaker/tom/crash/reverse parts,
  accelerating tuned rolls and rising build textures. Add pulse/edge chord timbres,
  independent quieter piano ornaments, section-aware limiter input and offline
  drum/transition energy analysis with regression bounds.

- Recorded `softPiano`/`grandPiano` bank helpers, backed by the existing Rust
  multisampler. The demo prepares a hash-pinned CC BY 3.0 Salamander bank explicitly,
  uses piano in its quieter sections, and develops a stronger sub/harmonic bassline,
  alternating FM/vowel/sync basses, sustained middle-register supersaws and clap layers.

- Global checkout CLI installation with `pnpm install:cli`, and `oxitone build`
  for a single ESM project artifact. Preview now executes bundled code, preserving
  source-relative assets and external SDK resolution, with last-good error recovery.

- Preserve the After the Horizon lead while developing a 20-track arrangement with
  chord plucks, Reese bridge bass, progressive drop layers, harmonic halo and phrase
  delay throws. New production processors shape timbres, drum room, buses and master.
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
