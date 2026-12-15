/** Create five standalone performance presets using one short Oxitone render as input. */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve, join } from "node:path";
import {
  Project,
  Pattern,
  applyPreset,
  loadPreset,
  savePreset,
  createWavetableChannelPreset,
  wavetable,
  type WavetableOptions,
  type WavetableGenre,
  type WavetablePresetId,
} from "@oxitone/core";

const root = resolve(import.meta.dirname, "../../../../target/examples/performance-bank");
await mkdir(root, { recursive: true });

async function makeSource() {
  const project = new Project({ sampleRate: 48000, blockSize: 128, seed: 79 });
  const channel = project.addChannel({
    instrument: wavetable({
      oscA: { wave: "organ", morphTo: "sine", position: 0.25 },
      oscB: { wave: "sine", octave: 1, level: 0 },
      fm: 0.03,
      modEnvelope: { attack: 0.004, decay: 0.14, sustain: 0 },
      modulation: [{ source: "modEnv", target: "fm", amount: 0.19 }],
      amp: { attack: 0.002, decay: 0.38, sustain: 0.45, release: 0.1 },
      filter: { cutoff: 9000 },
      oversampling: 2,
    }),
  });
  project
    .addTrack()
    .use(channel)
    .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 69, start: 0, duration: 0.75, velocity: 0.85 }] }))
    .at({ bar: 1 });
  const path = join(root, "source.wav");
  await project.renderWav({ path, bitDepth: "float32", dither: "none", end: { bar: 2 } });
  const wav = await readFile(path);
  if (wav.toString("ascii", 36, 40) !== "data" || wav.readUInt16LE(20) !== 3 || wav.readUInt16LE(22) !== 2)
    throw new Error("Expected the stereo float32 offline fixture");
  const mono = Array.from({ length: 9600 }, (_, i) => wav.readFloatLE(44 + 8 * (i + 256)));
  const peak = Math.max(...mono.map(Math.abs));
  return mono.map((x) => Math.round((32000 * x) / peak) / 32768);
}

const pcm = await makeSource();
const audio = { sampleRate: 48000, pcm, rootHz: 440 };
const spectral = { ...audio, mode: "spectral" as const, speed: 0.24 };
const grains = { ...audio, mode: "granular" as const, speed: -0.38, grainMs: 69 };
const drive = { macro: 2, slot: 0, parameter: "driveDb", from: 5, to: 15 };
const keys = [
  [53, 60, 63, 68],
  [49, 56, 60, 65],
  [51, 58, 62, 65],
  [48, 55, 58, 63],
];
const bass = [[29], [32], [29], [36]];
type Patch = {
  name: string;
  id: string;
  genre: WavetableGenre;
  base: WavetablePresetId;
  bpm: number;
  notes: number[][];
  level: number;
  options: WavetableOptions;
};
const patches: Patch[] = [
  {
    name: "Rain on Glass",
    id: "rainOnGlass",
    genre: "lofi",
    base: "porcelainTines",
    bpm: 82,
    level: 0.277,
    notes: keys,
    options: {
      oscA: { source: grains },
      oscC: { bank: "pair", source: spectral, level: 0.09 },
      performance: { stereo: { left: [0.69, 0.98, 1], right: [1, 0.96, 0.7] } },
      lfo2: { rateHz: 0.37 },
      fm: 0.01,
    },
  },
  {
    name: "Split Current",
    id: "splitCurrent",
    genre: "dubstep",
    base: "tidalWub",
    bpm: 140,
    level: 0.466,
    notes: bass,
    options: {
      oscB: {
        source: { mode: "extract", pcm, sampleRate: 48000, count: 6 },
        spectralWarp: { stretch: 1.8, tilt: 0.28 },
      },
      performance: {
        buses: [
          { sends: [1, 0.25, 0, 1], drive: 0.28, width: 0.58 },
          { sends: [0.15, 1, 1, 0], drive: 0.12, width: 1.18 },
        ],
        insertMacros: [drive],
      },
      macros: [0.12, 0.31, 0.23, 0.18],
      oversampling: 2,
    },
  },
  {
    name: "Chrome Syntax",
    id: "chromeSyntax",
    genre: "brostep",
    base: "ratchetJaw",
    bpm: 150,
    level: 0.69,
    notes: bass,
    options: {
      oscA: { warpMode: "asymmetric", warp: 0.4, warp2: { mode: "sync", amount: 0.18 } },
      oscC: { bank: "pair", source: spectral },
      macros: [0.15, 0.38, 0.1, 0.2],
      performance: { keyRatio: 0.5, insertMacros: [drive], bendRange: 24 },
      modulation: [
        { source: "lfo3", target: "warp2A", amount: 0.14 },
        { source: "lfo4", target: "positionC", amount: 0.42 },
        { source: "lfo2", target: "fm", amount: 0.08 },
        { source: "pressure", target: "cutoff", amount: 0.6 },
        { source: "slide", target: "warpA", amount: 0.44 },
        { source: "macro1", target: "positionA", amount: 0.41 },
        { source: "macro2", target: "fm", amount: 0.18 },
        { source: "macro3", target: "cutoff2", amount: 0.36 },
        { source: "macro4", target: "subLevel", amount: 0.19 },
      ],
    },
  },
  {
    name: "Side Street",
    id: "sideStreet",
    genre: "house",
    base: "terraceStab",
    bpm: 124,
    level: 1.88,
    notes: keys,
    options: {
      performance: {
        arp: {
          order: "bounce",
          stepBeats: 0.25,
          steps: [
            { semitones: 0, velocity: 0.78, gate: 0.62 },
            { semitones: 0, velocity: 0, gate: 0.5 },
            { semitones: 0, velocity: 1, gate: 0.89 },
            { semitones: 12, velocity: 0.75, gate: 0.52 },
          ],
        },
      },
      oscB: { pitch: 0.042 },
      oscC: { pitch: 12, level: 0.26 },
      macros: [0.16, 0.05, 0.16, 0.25],
    },
  },
  {
    name: "Iridescent",
    id: "iridescent",
    genre: "futureBass",
    base: "cloudLifts",
    bpm: 150,
    level: 0.4,
    notes: keys,
    options: {
      oscA: { unison: 5 },
      oscB: { source: spectral, unison: 2 },
      oscC: { source: grains, level: 0.34 },
      performance: {
        buses: [
          { sends: [1, 0, 0, 0], width: 1.08 },
          { sends: [0, 1, 1, 1], width: 0.65 },
        ],
        stereo: { left: [0.55, 1, 0.83, 1], right: [1, 0.72, 1, 0.63] },
      },
      lfo2: { rateHz: 1.25 },
    },
  },
];

const catalog = [];
for (const patch of patches) {
  const { genre, id, base, name, level, bpm, options } = patch;
  const dir = join(root, genre);
  await mkdir(dir, { recursive: true });
  const path = join(dir, id + ".oxitonepreset.json");
  const voice = createWavetableChannelPreset(base, options);
  await savePreset({ ...voice, name, level }, path);
  const { preset } = await loadPreset(path);
  const project = new Project({ sampleRate: 48000, blockSize: 128, seed: 79 });
  project.setTempo(bpm);
  const channel = project.addChannel({ name });
  await applyPreset(project, channel, preset);
  const notes = patch.notes.flatMap((chord, i) =>
    chord.map((pitch) => ({ pitch, start: 2 * i, duration: 1.93, velocity: i % 2 ? 0.76 : 0.84 })),
  );
  project
    .addTrack()
    .use(channel)
    .add(new Pattern({ lengthBeats: 8, notes }))
    .at({ bar: 1 });
  await writeFile(join(dir, id + ".snapshot.json"), JSON.stringify(project.snapshot()));
  const render = await project.renderWav({
    path: join(dir, id + ".wav"),
    bitDepth: "float32",
    dither: "none",
    end: { bar: 3 },
    tailSeconds: 1.5,
  });
  const { truePeakDbfs, integratedLufs, durationSeconds } = render.files[0]!;
  console.log(id, truePeakDbfs.toFixed(2), integratedLufs.toFixed(2));
  catalog.push({ genre, id, name, base, bpm, truePeakDbfs, integratedLufs, durationSeconds });
}
await writeFile(join(root, "catalog.json"), JSON.stringify(catalog, null, 2) + "\n");
if (catalog.some((p) => !(p.truePeakDbfs < -4 && p.integratedLufs >= -24 && p.integratedLufs <= -19)))
  throw new Error("Check performance preset gain and headroom");
