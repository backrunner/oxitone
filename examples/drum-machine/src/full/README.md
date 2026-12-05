# After the Horizon / 地平线之后

An original F# minor melodic dubstep composition: 140 BPM, 104 bars, 178.29 seconds
of music plus a three-second export tail. Intimate Soft/Felt Piano, Clean Electric
Guitar, and Concert Harp open the theme; Grand Piano, Violin & Cello sections, and
Timpani elevate the breakdown and builds; Drops unleash multi-engine synthesis
(`oxitone.wavetable`, `oxitone.additive`, `oxitone.noise`) and hybrid Circuit +
sampled CC0 electro/rock percussion (`oxitone.drumkit`).

The 53-track arrangement preserves every main lead note in both drops while stacking
a 28-partial vocal-reed double and octave glass shimmer. A sustained mono sub uses
`bassContour` and a fast kick-duck envelope; a separate `bassEnhancer`-driven harmonic
bassline translates the root on small speakers. `fmMetallic` turbine, `growl`/`vowel`
talking bass, `acidReso` neuro turnaround chugs, `hardSync` laser zaps, and wide Reese
layers alternate across non-overlapping pockets. Dual-cluster supersaws, center analog/PWM
body, 28-partial formant choir, gated white-noise sustain, PWM sheen, hard-sync edge,
and a 24-partial shimmer halo build the wall of sound. Beat-3 snares combine Circuit
crack, 190 Hz body, stereo noise wires, staggered claps, and `vintage-rock-kit` acoustic
snare/rimshots. MIDI channel sharing is applied only to an export copy; normal
playback/preview has no 16-track limit.

- `piano.ts` / `acoustic-assets.ts`: hash-verified Salamander piano and CC0 soundpack
  preparation (`clean-electric-guitar`, `violin-section-sustain`, `cello-section-sustain`,
  `concert-harp`, `timpani`, `synth-electro-kit`, `vintage-rock-kit`).
- `stack-patches.ts` / `synth-patches.ts` / `bass-patches.ts`: multi-engine wavetable,
  64-partial additive, and stereo multi-color noise patches. FM and phase warp stay
  separated to preserve upper-partial bandlimiting headroom.
- `drum-patches.ts` / `drum-buses.ts` / `drum-mix.ts` / `drum-arrangement.ts`: hybrid
  synthetic + sampled percussion, gated convolution room, `multibandTransient`, and
  accelerating 1/4→1/32 build rolls.
- `buses.ts` / `master-chain.ts` / `acoustic-channels.ts` / `mix.ts`: per-channel
  surgical shaping, `dynamicEq`, `multibandDynamics`, `exciter`, `stereoImager`,
  modulating `pitchShifter` shimmer return, and 8-stage mastering chain (`spectralBalancer`
  → `dynamicEq` → `busCompressor` → `warmth` → `stereoImager` → `maximizer` → `limiter`).
- `motion.ts` / `build-motion.ts` / `phrasing.ts` / `orchestration.ts` / `melodic-dubstep.ts`:
  S-curve sidechain pumping, formant/cutoff breathing, turnaround echo throws, and
  complete 104-bar orchestration.

From the repository root:

```sh
pnpm build
pnpm example:songs:prepare
pnpm example:songs
pnpm --filter @oxitone/example-drums songs:stems
pnpm build:wasm
pnpm example:songs:wasm
```

Preparation builds local drum libraries, verifies 120 Salamander FLAC files (registering
52 in keys 48–84), and installs/verifies the 7 CC0 soundpacks in the local soundpack
cache. Ordinary builds/tests never download assets; CI uses deterministic local WAV
fixtures (`fixtureSongAssets`). All render/verification commands are offline and never
open audio devices.

Outputs stay under `target/examples/full-songs`: `after-the-horizon.wav` (48 kHz
stereo PCM24), MIDI, snapshot, `CREDITS.txt`, and `report.json`. `drop-stems/` holds
eight bars of direct master-contribution bus taps and the master.

```sh
pnpm install:cli
oxitone preview examples/drum-machine/src/full/melodic-dubstep.ts
oxitone build examples/drum-machine/src/full/melodic-dubstep.ts -o target/examples/after-the-horizon.mjs
oxitone preview target/examples/after-the-horizon.mjs
```

Recordings: **Salamander Grand Piano v3** by Alexander Holm (**CC BY 3.0**, pinned
revision `3382bf9496bba2486f5ab0de55a264d1dfc38404`) and curated **CC0 1.0** acoustic,
orchestral, and drumkit soundpacks via `@oxitone/soundpacks`. Full attribution is
written to `target/examples/full-songs/CREDITS.txt`. No sample binaries are committed.
