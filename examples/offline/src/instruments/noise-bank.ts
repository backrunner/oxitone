/** Write portable noise presets and audition samples without opening an audio device. */
import { mkdir, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import {
  applyPreset,
  createNoiseChannelPreset,
  listNoisePresets,
  Pattern,
  Project,
  savePreset,
  type NoisePresetId,
} from "@oxitone/core";

const root = resolve(import.meta.dirname, "../../../../target/examples/noise-bank");
await mkdir(root, { recursive: true });

function song() {
  const project = new Project({ sampleRate: 48000, blockSize: 128, seed: 79 });
  project.setTempo(128);
  return project;
}

// One held note per sound. The instrument handles all movement and release.
async function layer(project: Project, id: NoisePresetId, start: number, duration: number, gain = 1) {
  const preset = createNoiseChannelPreset(id);
  const patch = preset.instrument.parameters["sweep.enabled"]
    ? createNoiseChannelPreset(id, { sweep: { beats: duration } })
    : preset;
  const channel = project.addChannel({ name: patch.name ?? id });
  await applyPreset(project, channel, patch);
  channel.level *= gain;
  const notes = [{ pitch: 60, start: 0, duration, velocity: 0.9 }];
  project
    .addTrack(id)
    .use(channel)
    .add(new Pattern({ lengthBeats: duration, notes }))
    .at({ bar: start });
}

async function render(project: Project, id: string, beats: number, tailSeconds: number) {
  const base = join(root, id);
  await writeFile(base + ".snapshot.json", JSON.stringify(project.snapshot()));
  const report = await project.renderWav({
    path: base + ".wav",
    bitDepth: "float32",
    dither: "none",
    end: { bar: Math.ceil(beats / 4) + 1 },
    tailSeconds,
  });
  const { truePeakDbfs, integratedLufs, durationSeconds } = report.files[0]!;
  console.log(id, truePeakDbfs.toFixed(2), integratedLufs.toFixed(2));
  if (!(truePeakDbfs < -1 && truePeakDbfs > -50)) throw new Error(`Check ${id} levels`);
  return { id, truePeakDbfs, integratedLufs, durationSeconds };
}

const catalog = [];
for (const { id, category } of listNoisePresets()) {
  const preset = createNoiseChannelPreset(id);
  await savePreset(preset, join(root, id + ".oxitonepreset.json"));
  const project = song();
  const beats = preset.instrument.parameters["sweep.beats"] ?? (category === "texture" ? 32 : 4);
  await layer(project, id, 1, beats);
  catalog.push(await render(project, id, beats, category === "texture" ? 5 : 3));
}

const demo = song();
await layer(demo, "distantWind", 1, 32, 0.78);
await layer(demo, "nightRain", 1, 15, 0.64);
await layer(demo, "shoreBreak", 3, 23, 0.67);
await layer(demo, "openAir", 6, 11, 0.58);
await layer(demo, "edmWhiteRiser", 9, 16);
await layer(demo, "reverseBreath", 12, 4, 0.46);
await layer(demo, "whiteImpactFall", 13, 8);
await layer(demo, "jetPass", 15, 4);
await layer(demo, "distantWind", 15, 8, 0.53);
catalog.push(await render(demo, "atmosphere-to-drop", 64, 5));
await writeFile(join(root, "catalog.json"), JSON.stringify(catalog, null, 2) + "\n");
