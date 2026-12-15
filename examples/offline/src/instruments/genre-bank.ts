/** Render the factory bank and verify file round-trips, with no audio device. */
import { mkdir, writeFile } from "node:fs/promises";
import { resolve, join } from "node:path";
import {
  Project,
  Pattern,
  listWavetablePresets,
  selectWavetablePresetPackage,
  listWavetablePresetPackages,
  createWavetableChannelPreset,
  savePreset,
  loadPreset,
  applyPreset,
  type WavetableGenre,
  type WavetableSound,
} from "@oxitone/core";

const tempos: Record<WavetableGenre, number> = {
  lofi: 82,
  dubstep: 140,
  brostep: 150,
  house: 124,
  progressiveHouse: 128,
  futureHouse: 126,
  futureBass: 150,
};
const packageId = process.argv[2];
const choice = listWavetablePresetPackages().find((info) => info.id === packageId);
if (packageId && !choice) throw new Error("Unknown package " + packageId);
const selected = choice && selectWavetablePresetPackage(choice.id);
const out = resolve(
  import.meta.dirname,
  "../../../../target/examples",
  selected ? "packages/" + selected.id : "genre-bank",
);
const catalog = [];

function phrase({ category, id, genre, role }: WavetableSound) {
  const notes: { pitch: number; start: number; duration: number; velocity: number }[] = [];
  const play = (start: number, duration: number, pitches: number[], velocity = 0.81) => {
    for (const pitch of pitches) notes.push({ pitch, start, duration, velocity });
  };
  if (role === "sub") {
    play(0, 1.05, [29]);
    play(1, 0.49, [36]);
    play(1.75, 0.61, [32]);
    play(2.5, 0.43, [39]);
    play(3.25, 0.67, [29]);
  } else if (category === "chord") {
    play(0, 1.45, [53]);
    play(1.5, 0.43, [56]);
    play(2.25, 1.61, [49]);
  } else if (category === "synth") {
    play(0, 1.93, [53]);
    play(2, 1.88, [49]);
  } else if (category === "bass") {
    if (genre === "house" || genre === "progressiveHouse" || genre === "futureHouse" || genre === "lofi") {
      play(0, 0.65, [36]);
      play(0.75, 0.24, [48], 0.69);
      play(1.5, 0.47, [43]);
      play(2.25, 0.5, [39]);
      play(3, 0.74, [34]);
    } else {
      play(0, 2, [29]);
      play(2, 0.5, [36]);
      play(2.75, 1, [32]);
    }
  } else if (category === "pad" || (category === "keys" && id !== "terraceStab")) {
    play(0, 1.92, [53, 60, 63, 68], 0.72);
    play(2, 1.76, [49, 56, 60, 65], 0.74);
  } else if (id === "terraceStab") {
    play(0.5, 0.32, [53]);
    play(1.5, 0.37, [53]);
    play(2.25, 0.22, [56]);
    play(3.5, 0.35, [58]);
  } else if (category === "organ") {
    play(0, 0.65, [41]);
    play(0.75, 0.32, [53, 56, 60]);
    play(1.5, 0.47, [48]);
    play(2.5, 0.34, [51, 55, 58]);
    play(3.25, 0.57, [53, 56, 60]);
  } else if (category === "fx") {
    play(0, 1, [65]);
    play(1.5, 0.62, [60], 0.67);
    play(2.5, 1.23, [53]);
  } else if (category === "lead") {
    play(0, 0.83, [65]);
    play(0.75, 0.46, [68]);
    play(1.5, 0.48, [72]);
    play(2, 0.85, [70]);
    play(2.75, 1, [65]);
  } else {
    [65, 72, 75, 68, 72, 70, 63].forEach((pitch, i) =>
      play([0, 0.5, 0.75, 1.5, 2, 2.75, 3.25][i]!, 0.45, [pitch], i % 2 ? 0.68 : 0.83),
    );
  }
  return new Pattern({ lengthBeats: 4, notes });
}

for (const patch of selected?.list() ?? listWavetablePresets()) {
  if (!selected && !patch.genre) continue;
  const { id, genre } = patch;
  const bpm = patch.packageId === "criticalMass" ? 150 : genre ? tempos[genre] : 118;
  const dir = join(out, genre ?? "essentials");
  await mkdir(dir, { recursive: true });
  const path = join(dir, id + ".oxitonepreset.json");
  await savePreset(selected?.channel(id) ?? createWavetableChannelPreset(id), path);
  const { preset } = await loadPreset(path);
  const project = new Project({ seed: 71, sampleRate: 48000, blockSize: 128 });
  project.setTempo(bpm);
  const channel = project.addChannel({ name: patch.name });
  await applyPreset(project, channel, preset);
  project.addTrack(patch.name).use(channel).add(phrase(patch)).at({ bar: 1 });
  await writeFile(join(dir, id + ".snapshot.json"), JSON.stringify(project.snapshot()));
  const render = await project.renderWav({
    path: join(dir, id + ".wav"),
    bitDepth: "float32",
    dither: "none",
    end: { bar: 2 },
    tailSeconds: 1.6,
  });
  const { truePeakDbfs, integratedLufs, durationSeconds } = render.files[0]!;
  catalog.push({ ...patch, bpm, truePeakDbfs, integratedLufs, durationSeconds });
  console.log(id, truePeakDbfs.toFixed(2), "dBTP", integratedLufs.toFixed(2), "LUFS");
}
await writeFile(join(out, "catalog.json"), JSON.stringify(catalog, null, 2) + "\n");
if (
  catalog.some(
    (p) =>
      p.truePeakDbfs > -4 || p.integratedLufs < -25 || p.integratedLufs > -19 || !Number.isFinite(p.integratedLufs),
  )
) {
  throw new Error("Check preset level and headroom in catalog.json");
}
