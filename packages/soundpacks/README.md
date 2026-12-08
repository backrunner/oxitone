# @oxitone/soundpacks

Curated, SHA-256-pinned multi-sampled pianos, guitars, basses, keys, vintage synths, world instruments, orchestral sections, mallets, percussion (`oxitone.multisampler@1.0.0`), and sampled drum kits (`oxitone.drumkit@1.0.0`) for Oxitone (**81 presets** / 80 pinned asset packs). Audio binaries stay outside Git and npm packages; the installer caches verified FLAC/WAV files locally and writes `CREDITS.txt` attribution manifests.

## Included Soundpacks (81 Presets)

- **Pianos (`piano`)**: `steinway-grand`, `salamander-grand` (`CC-BY-3.0`), `pop-grand` (`CC-BY-4.0`, Headroom Yamaha C3 close mic), `concert-hall-grand` (`CC-BY-4.0`, Headroom Yamaha C3 Decca Tree), `kawai-grand` (`CC0-1.0`, Kawai player close mic), `cp80-electric-grand` (`CC-BY-3.0`, Yamaha CP80), `rhodes-stage` (`CC-BY-4.0`, 1977 Rhodes Mark I Stage 73), `wurlitzer-ep200` (`CC-BY-3.0`), `pianet-t` (`CC-BY-3.0`, Hohner Pianet T), `tx81z-piano` (`CC0-1.0`, Yamaha TX81Z FM Piano), `living-room-upright`, `studio-upright`, `una-corda-soft`, `felt-piano`, `vintage-upright`, `fm-electric-piano`
- **Keys & Organs (`keys`)**: `harpsichord`, `pipe-organ`, `accordion`, `clavinet`, `celesta`
- **Guitars (`guitar`)**: `classical-guitar`, `clean-electric-guitar`, `jazz-electric-guitar`, `overdrive-guitar`, `distortion-guitar`, `steel-guitar`
- **Basses (`bass`)**: `finger-electric-bass`, `picked-electric-bass`, `lately-bass`, `jazz-bass`, `growl-bass`, `electric-upright-bass`, `contrabass-sustain`, `contrabass-pizzicato`
- **Plucked (`plucked`)**: `concert-harp`, `ukulele`, `kalimba`, `dan-tranh`
- **Strings (`strings`)**: `violin-section-sustain`, `violin-section-pizzicato`, `solo-violin`, `viola-section-sustain`, `viola-section-pizzicato`, `cello-section-sustain`, `cello-section-pizzicato`
- **Woodwinds (`woodwinds`)**: `flute`, `clarinet`, `oboe`, `bassoon`, `soprano-saxophone` (`CC-BY-4.0`), `alto-saxophone` (`CC-BY-4.0`), `tenor-saxophone`, `baritone-saxophone` (`CC-BY-4.0`), `harmonica`
- **Brass (`brass`)**: `french-horn`, `trumpet`, `trombone`, `tuba`
- **Mallets (`mallets`)**: `vibraphone`, `marimba`, `xylophone`, `glockenspiel`, `handpan`, `balafon`, `wine-glasses`
- **Percussion (`percussion`)**: `timpani`, `tubular-bells`
- **Vintage Synths & Pads (`synth`)**: `analog-brass`, `string-machine`, `synth-choir`, `sweep-pad`
- **Drums (`drums`, `oxitone.drumkit@1.0.0`)**: `studio-jazz-kit`, `lofi-acoustic-kit`, `vintage-rock-kit`, `modern-rock-kit` (`CC-BY-4.0`), `brush-indie-kit`, `analog-808-kit`, `synth-electro-kit`, `world-percussion-kit`, `modern-edm-kit` (`Unlicense`)

Every pack above is `CC0-1.0` Public Domain except `salamander-grand`, `cp80-electric-grand`, `wurlitzer-ep200`, and `pianet-t` (`CC-BY-3.0`), `pop-grand`, `concert-hall-grand`, `rhodes-stage`, `soprano-saxophone`, `alto-saxophone`, `baritone-saxophone`, and `modern-rock-kit` (`CC-BY-4.0`), and `modern-edm-kit` (`Unlicense`, also public domain).

## Usage

```ts
import { Pattern, Project, additivePreset, chord, wavetablePreset } from "oxitone";
import {
  addDrumChannel,
  addSoundpackChannel,
  bass,
  drumKit,
  guitar,
  mallet,
  piano,
  prepareSoundpacks,
} from "oxitone/soundpacks";

await prepareSoundpacks(["felt-piano", "classical-guitar", "finger-electric-bass", "vibraphone", "studio-jazz-kit"]);

const project = new Project({ name: "Ensemble", seed: 1 });
const felt = addSoundpackChannel(project, "felt-piano", { keyRange: [48, 84] });
const drums = addDrumChannel(project, "studio", { kick: { level: 1.15 }, hat: { decay: 0.55 } });
const kit808 = project.addChannel({ instrument: drumKit(project, "808", { tone: -0.15 }) });
const nylons = project.addChannel({ instrument: guitar(project, "classical") });
const bassCh = project.addChannel({ instrument: bass(project, "finger") });
const vibes = project.addChannel({ instrument: mallet(project, "vibraphone") });
const upright = project.addChannel({ instrument: piano(project, "upright", { keyRange: [48, 84] }) });
const lead = project.addChannel({ instrument: wavetablePreset("hypersawAnthem") });
const organ = project.addChannel({ instrument: additivePreset("jazzDrawbarOrgan") });

project
  .addTrack("Drums")
  .use(drums)
  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 36, start: 0, duration: 0.25, velocity: 0.9 }] }))
  .at({ bar: 1 });
project.addTrack("Felt").use(felt).add(chord(60, "minor")).at({ bar: 1 });
project.addTrack("Nylon").use(nylons).add(chord(60, "minor")).at({ bar: 1 });
void [kit808, bassCh, vibes, upright, lead, organ];
await project.renderWav({ path: "ensemble.wav", tailSeconds: 1.5 });
```

## CLI

```sh
oxitone soundpacks list
oxitone soundpacks list --category drums
oxitone soundpacks install --category drums
oxitone soundpacks install --category guitar
oxitone soundpacks install felt-piano classical-guitar vibraphone pipe-organ studio-jazz-kit
oxitone soundpacks verify all
```

Default cache path: `$OXITONE_SOUNDPACK_DIR` or `~/.cache/oxitone/soundpacks`.
