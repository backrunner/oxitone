# Performance patches

These five channel presets complement the 36 built-in presets. Each starts with an original factory
sound and adds performance controls or a new sound source. The [generator](../src/instruments/performance-bank.ts)
renders an Oxitone instrument at A4, takes 9,600 mono samples and uses that material throughout.
No plug-ins, external samples or audio device are needed.

| Patch         | Style       | Play it                                                                                                              |
| ------------- | ----------- | -------------------------------------------------------------------------------------------------------------------- |
| Rain on Glass | Lo-fi       | Play soft seventh chords. A reverse granular layer crosses a slowly scanning spectral octave.                        |
| Split Current | Dubstep     | Hold a low F. A detected cycle feeds a stretched upper voice. Macro 2 opens the vowel and drives the first insert.   |
| Chrome Syntax | Brostep     | Use short bass notes. Pressure opens the filter and CC74 changes the first warp. Macro 2 controls FM and distortion. |
| Side Street   | House       | Hold three or four notes. Every second sixteenth in the four-step pattern rests. The last step jumps an octave.      |
| Iridescent    | Future bass | Voice a chord across two octaves. Saws, spectral peaks and reverse grains use different stereo widths.               |

## Build and play

From the repository root after building the native and SDK packages, run

```sh
node examples/offline/src/instruments/performance-bank.ts
pnpm build:wasm --full
node scripts/smoke/instruments/genre-parity.mjs --performance
```

The generator saves, reloads and applies a complete preset for each patch in
`target/examples/performance-bank/<genre>/`. Each has a two-bar stereo WAV,
a snapshot and an entry in catalog.json. The parity check compares full stereo float output
and guards Wasm allocations over 512 processing blocks per sound.

```ts
import { Project, applyPreset, loadPreset } from "oxitone";

const project = new Project({ sampleRate: 48000, blockSize: 128 });
project.setTempo(124);
const channel = project.addChannel();
const { preset } = await loadPreset("target/examples/performance-bank/house/sideStreet.oxitonepreset.json");
await applyPreset(project, channel, preset);
```

Assign a pattern with sustained chords to this channel. The tempo follows the project.
The internal arpeggiator changes audio playback. Standard MIDI export retains the played chords.

## Design a patch

The following function accepts normalized, mono PCM from a pitched recording you can share.
Use 256–65,536 points. The samples travel in the Oxitone preset, so no sample path is needed.
For non-periodic sound, use a granular or spectral layer with an explicit root frequency.
A waveform extraction without an identifiable fundamental fails validation.

```ts
import { createWavetableChannelPreset } from "oxitone";

export function upperVoice(pcm: number[], sampleRate: number) {
  return createWavetableChannelPreset("tidalWub", {
    oscB: {
      bank: "pair",
      source: { mode: "extract", pcm, sampleRate, count: 8 },
      spectralWarp: { stretch: 1.7, tilt: 0.12 },
      warpMode: "bend",
      warp: 0.15,
      warp2: { mode: "asymmetric", amount: 0.21 },
    },
    performance: {
      bendRange: 24,
      keyRatio: 0.5,
      buses: [
        { sends: [1, 0.2, 0, 1], drive: 0.12 },
        { sends: [0, 1, 1, 0], width: 1.2 },
      ],
      insertMacros: [{ macro: 2, slot: 0, parameter: "driveDb", from: 5, to: 15 }],
    },
    oversampling: 2,
  });
}
```

Insert mappings follow the numbered slots. Update them if you reorder the rack. For independent
note gestures use poly mode and connect a MIDI-emitting instrument or insert through
`origin.routeMidi(origin.instrumentInstance, [channel])`. Channel 1 controls the lower zone
and channels 2–16 carry member notes. This path uses the embedded Rust instrument in an
isolated graph. It does not open hardware MIDI input or configure an external controller.

See the [synthesis contract](../../../.agents/docs/13-electronic-production.md) for ranges and limits.
The [offline measurements](../../../benchmarks/results/2026-12-15-performance-bank.json) include two runs of the
synth benchmark and a separate simulated sink test.
Patch exchange is limited to Oxitone's own format. No third-party proprietary preset import is planned.
