# Noise instruments for atmospheres and transitions

Hold one note to sustain a texture. For a transition, match the note length to
`sweep.beats` so the filter reaches its destination on the next downbeat.
The sweep follows project tempo. Amp attack and release use seconds.

```ts
import { Project, Pattern, applyPreset, createNoiseChannelPreset, noisePreset, whiteNoise } from "oxitone";

const project = new Project({ sampleRate: 48000, blockSize: 128 });
project.setTempo(128);
const wind = project.addChannel({ name: "Wind" });
await applyPreset(project, wind, createNoiseChannelPreset("distantWind", { drift: { pan: 0.24 } }));

const rise = project.addChannel({
  name: "Two-bar rise",
  instrument: noisePreset("edmWhiteRiser", { sweep: { beats: 8 } }),
});
const fall = project.addChannel({
  name: "Downbeat",
  instrument: whiteNoise({
    level: 0.28,
    filter: { type: "lowpass", lowCutHz: 150, cutoff: 16000 },
    sweep: { toHz: 360, beats: 4, curve: -0.25, fade: -1 },
  }),
});

function hold(duration: number) {
  return new Pattern({ lengthBeats: duration, notes: [{ pitch: 60, start: 0, duration, velocity: 0.9 }] });
}

project.addTrack("Bed").use(wind).add(hold(16)).at({ bar: 1 });
project.addTrack("Lift").use(rise).add(hold(8)).at({ bar: 3 });
project.addTrack("Fall").use(fall).add(hold(4)).at({ bar: 5 });
await project.renderWav({ path: "transition.wav", bitDepth: "float32", end: { bar: 6 }, tailSeconds: 4 });
```

## Choose a patch

| Sound                      | Preset ID                             | Suggested note        |
| -------------------------- | ------------------------------------- | --------------------- |
| Wide filtered air          | `openAir`                             | 8–32 beats            |
| Resonant gusts             | `distantWind`                         | 16 beats or more      |
| Swelling pink surf         | `shoreBreak`                          | 32 beats or more      |
| Scattered droplets         | `nightRain`                           | 8 beats or more       |
| Tape and vinyl beds        | `warmPinkTapeBed`, `vinylDustCrackle` | Hold through a phrase |
| Rising band of white noise | `edmWhiteRiser`                       | 16 beats              |
| Descending white wash      | `whiteImpactFall`                     | 8 beats               |
| Short reverse swell        | `reverseBreath`                       | 2 beats               |
| Falling pink band          | `jetPass`                             | 4 beats               |
| Percussion layers          | `snareWireSnap`, `airyHatSizzle`      | One short hit         |
| Unfiltered stereo or mono  | `pureWhiteNoise`, `monoWhiteUtility`  | Hold as needed        |

`noisePreset(id, overrides?)` returns a dry instrument. `createNoiseChannelPreset(id, overrides?)`
includes the channel trim and inserts. The optional overrides change instrument settings
only. To keep the full bandwidth of a raw generator, use
`whiteNoise({ filter: { type: "off" }, level: 0.1 })`. Start with a low level when layering noise.

In **Sweep & Drift**, Start shares the main filter cutoff. Positive Curve delays the
steepest motion until the end. Negative Curve moves quickly at the start. Fade of
+1 swells from silence, −1 falls to silence, and 0 retains the amp envelope alone.
After the sweep the voice holds the endpoint until released. A short release keeps a
drop clear. For atmospheres, raise drift cutoff depth in semitones and set the rate
around 0.2–0.5 Hz. A fixed seed reproduces the same motion for the same notes.

## Render the bank

From the repository root after `pnpm build`, run the following commands.

```sh
node examples/offline/dist/instruments/noise-bank.js
pnpm build:oxp --plugins oxitone.noise --out target/examples/noise-bank
```

The [example](../src/instruments/noise-bank.ts) writes 14 portable channel presets, 48 kHz stereo
float WAVs, snapshots, a catalog with loudness and true peaks, and a 35-second
`atmosphere-to-drop.wav` in `target/examples/noise-bank/`. The riser starts at 15 s
and the downbeat lands at 22.5 s. The second command packages the dry instrument for
the current host architecture. The channel presets use additional built-in effects.

To compare all WAVs with the full Wasm engine and run a separate OXP comparison,
build the same master limiter for the engine with built-ins disabled. The optional
last check plays eight voices into a simulated sink for ten seconds.

```sh
pnpm build:wasm --full
pnpm build:oxp --plugins oxitone.limiter --out target/noise-checks
node scripts/smoke/instruments/noise-bank.mjs
node scripts/smoke/instruments/noise-bank.mjs --simulated
```
