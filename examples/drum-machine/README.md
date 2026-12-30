# Midnight Circuit / 午夜回路

For the flagship three-minute **melodic dubstep** project with electronic drums, recorded instruments, and layered
native synths, see [After the Horizon](../after-the-horizon/README.md).

A self-contained 112 BPM, 16-bar electronic groove: native kick/snare/closed and
open hats, round bass, Am7–Fmaj7–Cmaj7–G6 keys and a bell motif. Intro, breakdown,
fills and a fade ending are authored in [src/score/song.ts](src/score/song.ts). Duration is
about 36 seconds including a two-second export tail.

From the repository root:

```sh
pnpm install --frozen-lockfile
pnpm build
pnpm example:drums
```

The command builds and packages all 5 standalone `.oxp` plugins used by the piece — the unpublished
`oxitone-example-drums` Rust cdylib (`#![forbid(unsafe_code)]`, Plugin ABI `oxitone_plugin_entry_v1`),
the reference C gain effect (`fixture.gain`), and the first-party `oxitone.wavetable`, `oxitone.delay`,
and `oxitone.limiter` plugins — with bundled declarative GPUI panels (`ui/panel.json`) and SHA-256 locks.
It executes the full render on a pure-`.oxp` decoupled engine (`loadBuiltins: false`, `registerOxp`; see
[OXP & Plugin ABI](../../docs/oxp.md)). All audio DSP runs entirely in native `.oxp` plugins; TypeScript
only writes notes and control data.

The native panel groups **Kick**, **Snare**, **Hi-hats** and **Master**. The local decay multipliers act on one sound, while **Master** sets decay and output across the kit. The OXP build and both drum projects read the same [Circuit Drums layout](../panels/circuit-drums.json). [Reference Gain](../panels/reference-gain.json) uses a calibrated fader with unity at its center.

Outputs in `target/examples/drum-machine`:

- `midnight-circuit.wav`: 48 kHz stereo, 24-bit, deterministic TPDF dither.
- `drums-only.wav`: the same arrangement with only the drum track enabled.
- `midnight-circuit.mid`: four MIDI tracks, drums explicitly on channel 10.
- `project/` and `midnight-circuit.snapshot.json`: editable authoring data.
- `report.json`: library hashes, parameter verification, peak/true-peak/LUFS,
  MIDI diagnostics, fault counters and restored-render SHA-256 parity.

`src/export/verify.ts` checks real N-API → Rust → drum library → gain library → WAV:
unity/bypass PCM parity, 6.0206 dB attenuation for half instrument volume and half
effect gain, initial/host/automation parity, automation precedence, block sizes
64/128/256, decay response and invalid parameter rejection. `pnpm test` includes
this check. Rust tests cover pad output, choke, reset, event offsets, tail and zero
heap allocations/frees in processing and reset.

To render a restored project, register the two libraries on an engine, then use
`renderWav(engine, restored.snapshot(), options)` as in `src/index.ts`. The general
CLI and `Project.renderWav()` do not inherit a different engine's plugin registry.
The project contains no samples or machine-specific library paths. MIDI retains
notes and tempo; plugin automation and the synthesized timbres are in the WAV and
project, with skipped MIDI automation listed in the report.

The supplied drum plugin uses one fixed voice per pad: MIDI 36 kick, 38 snare,
42 closed hat, 46 open hat. Hits retrigger the pad, note-offs are ignored, and a
closed hat fades the open hat over at most 5 ms. `kickTune` sets the settled pitch in Hz,
`kickSweep` adds an initial pitch excursion in Hz, and `snareTune` sets the drumhead's first mode in Hz.
`volume` is a linear 0..1 gain. `decay` is a 0.5..2 duration multiplier sampled when each hit starts. The noise generator resets to a
fixed seed. These are local unsigned example libraries, not published platform
packages or arbitrary third-party compatibility certification.
