# Wavetable sound bank

Oxitone ships 170 wavetable sounds. Each of the eight genre packages includes two or more
sounds for every role and four performance macros per sound. Essentials contains the original
16 cross-genre designs with updated channel gains. Five separate [hybrid examples](PERFORMANCE.md)
use rendered input audio and are excluded from these counts.

| Package       | ID             | Style             | Sounds | Start with                              |
| ------------- | -------------- | ----------------- | -----: | --------------------------------------- |
| Paper Room    | `paperRoom`    | Lo-fi             |     18 | Wick Piano, Round Pillow, Tea Leaves    |
| Tidal Grid    | `tidalGrid`    | Dubstep           |     24 | Floorquake, Riot Vowel, Mainstage Hit   |
| Critical Mass | `criticalMass` | Dubstep           |     18 | Core Breach, Slag Hammer, Deep Reactor  |
| Iron Arc      | `ironArc`      | Brostep           |     18 | Jaw Crusher, Rivet Stab, Pixel Howl     |
| Night Bus     | `nightBus`     | House             |     18 | Club Weight, Amber Stab, Side Street    |
| Highline      | `highline`     | Progressive house |     18 | Beacon Line, Festival Flags, Overpass   |
| Chrome Bounce | `chromeBounce` | Future house      |     18 | Elastic Club, Tin Roof, Skip Jack       |
| Open Sky      | `openSky`      | Future bass       |     22 | Cloud Lifts, Dayglow Stack, Aurora Rush |
| Essentials    | `essentials`   | Mixed             |     16 | Crystal Glass Bell, Dreamy Keys         |

See the [club demos and design notes](CLUB-BANK.md) for the listening order, the 34 public
preview references and measurements. A `genre: "dubstep"` query returns the 42 sounds in both
Tidal Grid and Critical Mass. Use `packageId` to select one of them.

### Select a package

```ts
import { Project, applyPreset, listWavetablePresetPackages, selectWavetablePresetPackage } from "oxitone";

const packages = listWavetablePresetPackages();
const house = selectWavetablePresetPackage("nightBus");
const sub = house.list({ role: "sub" });
const project = new Project({ sampleRate: 48000, blockSize: 128 });
const channel = project.addChannel({ name: "House sub" });
await applyPreset(project, channel, house.channel("clubWeight"));
const dryChord = house.instrument("amberStab", { macros: [0.25, 0.1, 0.2, 0.16] });
```

Selections are independent. The global catalog also accepts `packageId` and `role`.
Roles are `key`, `bass`, `sub`, `pluck`, `lead`, `chord` and `synth`. Category retains
details such as organ, mallet, arp, pad and texture. Play the one-key chord voicings
with one finger. Play Cloud Lifts and Ribbon Chop polyphonically. Use a single low
note for a sub, and allow overlapping notes to engage legato glide.

### Browse the original genre selections

The first 20 genre patches are listed below. Set each macro between 0 and 1.
Use a low register for the basses. Terrace Stab already supplies the fifth and minor seventh.

| Style        | Try first                                                          | Other sounds                               | Demo BPM |
| ------------ | ------------------------------------------------------------------ | ------------------------------------------ | -------- |
| `lofi`       | Porcelain Tines, a velocity-sensitive piano with a short FM attack | Motel Vibrato, Felt Cassette, Dust Pocket  | 82       |
| `dubstep`    | Tidal Wub, opposing cutoff sweeps over a steady sub                | Hollow Step, Sinkhole Reese, Sonar Drop    | 140      |
| `brostep`    | Ratchet Jaw, a two-syllable growl with a separate vowel layer      | Alloy Yell, Switchback Laser, Breaker Call | 150      |
| `house`      | Terrace Stab, a one-key minor seventh shell                        | Garage Organ, Rubber Bounce, Balcony Pluck | 124      |
| `futureBass` | Cloud Lifts, a pulsing saw stack with a centered core              | Ribbon Chop, Prism Bells, Afterglow Lead   | 150      |

```ts
import {
  Project,
  applyPreset,
  createWavetableChannelPreset,
  listWavetablePresets,
  loadPreset,
  savePreset,
  wavetablePreset,
} from "oxitone";

const project = new Project({ sampleRate: 48000, blockSize: 128 });
project.setTempo(150);
const basses = listWavetablePresets({ genre: "brostep", category: "bass" });
const dry = wavetablePreset("ratchetJaw", { macros: [0.3, 0.2, 0.1, 0.15] });
const channel = project.addChannel({ instrument: dry });
const patch = createWavetableChannelPreset("ratchetJaw", {
  oscC: { level: 0.22 },
  filter2: { cutoff: 1490 },
  macros: [0.3, 0.2, 0.1, 0.15],
  oversampling: 2,
});
await savePreset(patch, "jaw.oxitonepreset.json");
const { preset } = await loadPreset("jaw.oxitonepreset.json");
await applyPreset(project, channel, preset);
```

The channel preset includes inserts and fader level. The dry instrument excludes both.
Object overrides merge by component. Arrays replace the corresponding array.
Catalog tags and macro labels stay in the catalog. Stored controls, routes, custom cycles
and FX travel with the preset. Use `createChannelPreset(channel)` to capture further edits.

## Design a new sound

```ts
import { wavetable } from "oxitone";

const cycle = (harmonic: number) => Array.from({ length: 256 }, (_, i) => Math.sin((2 * Math.PI * harmonic * i) / 256));
const voice = wavetable({
  oscA: { frames: [cycle(1), cycle(3)], position: 0.5 },
  oscC: { wave: "triangle", octave: 1, level: 0.18 },
  filter2: { routing: "parallel", type: "bandpass", cutoff: 1600, mix: 0.2 },
  lfo3: { beats: 2, points: [-1, 0.8, 0.2, -0.3, 1, -0.2] },
  modulation: [
    { source: "lfo3", target: "positionA", amount: 0.5 },
    { source: "lfo3", target: "cutoff2", amount: -0.3 },
  ],
});
```

Each oscillator accepts 1–16 single cycles of 32–2048 normalized samples each.
Omit the duplicate endpoint. The Pair bank uses these frames. A named bank takes
precedence. The two drawn LFOs accept 2–16 bipolar points and smooth or linear
interpolation. Set `mode: "oneShot"` to hold the last value. A loop returns to
the first value. One beat is a quarter note.

## Reference study and feature coverage

The comparison covers [Vital](https://vital.audio/) and [Serum 2](https://xferrecords.com/products/serum-2).
The files studied were from [Miserlou's Vital collection](https://github.com/Miserlou/VitalPresets),
[muted.io](https://muted.io/vital-presets/) and [Miserlou's Serum patches](https://github.com/Miserlou/SynthRecipies).
The archives listed 2,124 and 50 Vital files and 222 Serum FXP files. The observations below
come from selected patches. For Vital, the study examined oscillator settings, routing and active effects.
For Serum 1 FXP, it examined readable table references, notes and macro labels in decompressed chunks.
No source samples, tables, presets or vendor code ship with this bank.

For this expansion, [Vitality Vol. 3](https://forum.vital.audio/t/cool-wav-vitality-vol-3-20-free-presets/10084)
separates 808s from other basses. [Bossfight](https://forum.vital.audio/t/new-brostep-preset-pack-for-vital/10064)
pairs a large bass selection with keys, leads and source tables. Here the low register has
centered subs and a separate group of modulated basses. The [Serum house walkthrough](https://monosounds.studio/how-to-make-house-in-serum-2-free-presets-inside/)
illustrates short pitch attacks, one-key intervals and linked pluck envelopes. Compare Short Stamp,
Amber Stab and Side Street. The [Serum lo-fi collection](https://www.hitproducerstash.com/presets/serum-lofi-masterpack)
and [VD Sounds' Vital catalog](https://vdsounds.itch.io/) informed the contrast between
muted keys, soft bells, pumping chords and wide leads. Only public descriptions and techniques
were used for the expansion. The [Vial comparison](VITAL-AB.md) uses the hosted instrument directly.

| Reference observation                                                                                                                               | Oxitone implementation                                                                                                                      |
| --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Vital's Plucky Lofi Sin and lofi joy use a sparse tonal core with envelope-driven texture.                                                          | Felt Cassette limits brush noise to the opening transient. Porcelain Tines separates a velocity-sensitive FM hit from the long tone.        |
| OG Dubstep Wub sends one LFO to both filters, source volume and sample volume.                                                                      | Tidal Wub opens the first cutoff as the second falls, with amplitude and noise on the same clock.                                           |
| Growl Base separates table scanning and amplitude movement. The Serum growl patch labels controls for table position and LFO speed.                 | Ratchet Jaw separates fast syllables and slow FM, with a fixed-pitch sub. This is a brostep interpretation of growl and screech techniques. |
| One Touch House Stabs stacks the root, fifth and minor seventh, with separate cutoff macros. The Serum house pluck references analog and FM tables. | Terrace Stab splits the root and upper interval pair. Rubber Bounce uses a short FM envelope for the attack.                                |
| Supersaw Lofi Chords uses octave layers. GenericFuturebassChords suggests layering and a separate sub.                                              | Cloud Lifts keeps a centered saw under two spread stacks. Ribbon Chop uses independent level and filter curves.                             |

| Capability          | Current scope                                                                                                                                                                                                         |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Wavetable synthesis | Three 16-voice oscillators, dual phase warps, harmonic stretch and tilt, PCM pitch detection, independent custom frames and two filters.                                                                              |
| Expressive control  | Four LFOs, key tracking through audio rates, independent stereo curves, three envelopes, four macros and 16 routes. The embedded instrument accepts MIDI 1.0 lower-zone bend, pressure and slide via Channel routing. |
| Hybrid workflow     | Mix wave, granular and spectral oscillators in one patch. The arpeggiator accepts up to 64 programmed steps. Granular playback uses two heads and spectral playback tracks 20 peaks.                                  |
| Patches and effects | Two internal stereo buses, filter routing and channel inserts with macro mappings. See the [performance patches](PERFORMANCE.md).                                                                                     |

Oxitone uses its own preset format. Third-party proprietary preset readers and converters are excluded.
The reference study describes sound-design techniques. It does not imply format compatibility or listening parity.

## Reproduce the measurements

After building native and workspace packages, run these commands from the repository root.

```sh
node examples/offline/src/instruments/genre-bank.ts
node examples/offline/src/instruments/genre-bank.ts essentials
pnpm build:wasm --full
node scripts/smoke/instruments/genre-parity.mjs
node scripts/smoke/instruments/genre-parity.mjs --essentials
node examples/web/scripts/library/build.mjs
node examples/web/scripts/library/smoke.mjs
cargo test -p oxitone-instruments layer_tests -- --nocapture
cargo bench -p oxitone-bench --bench synth_motion
```

The [offline example](../src/instruments/genre-bank.ts) saves, reloads and applies every genre patch,
then renders one role-specific bar with a 1.6 s tail to `target/examples/genre-bank/`.
An optional package ID such as `nightBus` renders just that package to `target/examples/packages/<id>/`.
The browser builder uses both complete sets (the default run and Essentials), FFmpeg with
libmp3lame and zip. Open `target/examples/Oxitone.html` directly. The page embeds 192 kbps
previews, waveform peaks, presets and ZIP downloads. No server or network is needed.
Extract `Oxitone-Factory.zip` or a single package ZIP and open individual files with `loadPreset`.
The larger `Oxitone-Studio.zip` also includes the browser and the original 48 kHz stereo float WAVs.
The package manifest supplies role, macro and WAV measurements. It is not a project file.
The [Wasm check](../../../scripts/smoke/instruments/genre-parity.mjs) compares every stereo float
sample and checks allocator counters across 512 process blocks per patch. The
[current audit](../../../benchmarks/results/2026-12-15-club.json) covers all nine packages.
The [previous factory audit](../../../benchmarks/results/2026-12-15-factory.json) covers the original six.
The [earlier measurement record](../../../benchmarks/results/2026-12-15-genre-bank.json)
covers the first 20. These checks cover headroom, mono compatibility, repeatability
and one FM alias probe. They cannot establish listening preference or equivalence
with the commercial plug-ins. Test the actual voice count and inserts before
enabling higher rates on dense chords.
