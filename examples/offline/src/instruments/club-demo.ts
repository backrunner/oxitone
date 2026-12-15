/** Four-bar listening examples. All tracks, including drums, use native synthesis. */
import { mkdir } from "node:fs/promises";
import { join, resolve } from "node:path";
import {
  Pattern,
  Project,
  applyPreset,
  noisePreset,
  wavetable,
  selectWavetablePresetPackage,
  type WavetablePresetId,
  type WavetablePackageId,
} from "@oxitone/core";

const out = resolve(import.meta.dirname, "../../../../target/examples/club");
await mkdir(out, { recursive: true });

type Hit = [start: number, pitch: number, duration: number, velocity?: number];
const bars = [0, 4, 8, 12];
const loop = (hits: Hit[]): Hit[] => bars.flatMap((t) => hits.map(([start, ...note]): Hit => [t + start, ...note]));
function pattern(hits: Hit[]) {
  return new Pattern({
    lengthBeats: 16,
    notes: hits.map(([start, pitch, duration, velocity = 0.82]) => ({ start, pitch, duration, velocity })),
  });
}

function drums(project: Project, four: boolean) {
  const kick = project.addChannel({
    name: "Kick",
    level: 0.83,
    instrument: wavetable({
      oscA: { bank: "foldSine", position: 0.12 },
      mix: 0,
      filter: { type: "off" },
      modEnvelope: { attack: 0, decay: 0.072, decayCurve: -0.79, sustain: 0 },
      modulation: [
        { source: "modEnv", target: "pitch", amount: 1 },
        { source: "modEnv", target: "noiseLevel", amount: 0.061 },
      ],
      amp: { attack: 0.001, decay: 0.255, decayCurve: -0.34, sustain: 0, release: 0.047 },
    }),
  });
  const rim = project.addChannel({
    name: "Rim",
    level: 0.31,
    instrument: wavetable({
      oscA: { wave: "sine" },
      mix: 0,
      amp: { attack: 0.001, decay: 0.139, sustain: 0, release: 0.05 },
      modEnvelope: { attack: 0, decay: 0.036, sustain: 0 },
      modulation: [{ source: "modEnv", target: "pitch", amount: 0.56 }],
    }),
  });
  const snare = project.addChannel({ name: "Snare", level: 0.32, instrument: noisePreset("snareWireSnap") });
  const hats = project.addChannel({ name: "Hats", level: 0.11, instrument: noisePreset("airyHatSizzle") });
  const kicks = bars.flatMap((t, i) =>
    (four ? [0, 1, 2, 3] : i % 2 ? [0, 1.25, 2.75] : [0, 1.5, 3.25]).map((s): Hit => [t + s, 29, 0.45, 0.96]),
  );
  const backbeat = loop(
    four
      ? [
          [1, 53, 0.36],
          [3, 53, 0.36],
        ]
      : [[2, 53, 0.36]],
  );
  const ticks = loop([
    [0.5, 60, 0.18],
    [1.5, 60, 0.18],
    [1.75, 60, 0.12, 0.44],
    [2.5, 60, 0.16],
    [3.5, 60, 0.16],
    [3.75, 60, 0.12, 0.53],
  ]);
  for (const [channel, hits] of [
    [kick, kicks],
    [snare, backbeat],
    [rim, backbeat],
    [hats, ticks],
  ] as const) {
    project.addTrack(channel.name).use(channel).add(pattern(hits)).at({ bar: 1 });
  }
}

const hook: Hit[] = [
  [0.5, 72, 0.8],
  [1.25, 68, 0.28],
  [1.75, 65, 1],
  [3, 68, 0.79],
  [3.75, 72, 0.3],
  [4.5, 73, 0.62],
  [5.25, 72, 0.48],
  [6, 68, 0.7],
  [6.75, 65, 1],
  [8, 63, 0.37],
  [8.5, 68, 0.68],
  [9.25, 72, 0.7],
  [10, 75, 1.1],
  [11, 72, 0.72],
  [12.25, 70, 0.73],
  [13, 67, 0.44],
  [13.5, 63, 0.45],
  [14, 65, 1.1],
  [15.25, 63, 0.48],
];

async function scene(id: WavetablePackageId, bpm: number) {
  const project = new Project({ name: id, seed: 71, sampleRate: 48000, blockSize: 128 });
  project.setTempo(bpm);
  project.master.level = 0.55;
  const pack = selectWavetablePresetPackage(id);
  const layer = async (voice: WavetablePresetId, scale: number, hits: Hit[]) => {
    const channel = project.addChannel({ name: voice });
    await applyPreset(project, channel, pack.channel(voice));
    channel.level *= scale;
    project.addTrack(voice).use(channel).add(pattern(hits)).at({ bar: 1 });
  };
  drums(project, id === "highline" || id === "chromeBounce");
  if (id === "tidalGrid" || id === "criticalMass") {
    const dark = id === "criticalMass";
    await layer(dark ? "coreBreach" : "floorquake", 0.91, [
      [0.25, 29, 1.69],
      [4, 29, 0.8],
      [8, 29, 1.94],
      [13.5, 32, 0.48],
    ]);
    await layer(dark ? "slagHammer" : "flashCrush", 0.87, [
      [2.5, 36, 0.48],
      [3, 32, 0.43],
      [5, 29, 0.86],
      [10.5, 29, 1.39],
      [15, 29, 0.48],
    ]);
    await layer(dark ? "deepReactor" : "riotVowel", 0.93, [
      [6.25, 32, 1.6],
      [12, 29, 1.42],
      [14.25, 36, 0.7],
    ]);
    await layer(dark ? "blackoutStab" : "mainstageHit", 0.45, [
      [0, 53, 0.4],
      [4, 53, 0.4],
      [8, 53, 0.4],
      [12, 53, 0.4],
    ]);
    await layer(dark ? "gridAlarm" : "arenaCall", 0.49, [
      [1.75, 72, 0.51],
      [3.5, 68, 0.5],
      [7.5, 65, 0.37],
      [9.75, 72, 0.44],
      [11.5, 75, 0.39],
      [15.5, 65, 0.4],
    ]);
  } else if (id === "chromeBounce") {
    await layer(
      "elasticClub",
      0.89,
      loop([
        [0.5, 41, 0.32],
        [1.25, 41, 0.4],
        [1.59, 53, 0.22],
        [3.5, 39, 0.27],
      ]),
    );
    await layer(
      "springHeel",
      0.95,
      loop([
        [2.25, 36, 0.3],
        [2.75, 39, 0.22],
      ]),
    );
    await layer(
      "tinRoof",
      0.37,
      loop([
        [0, 53, 0.21],
        [1.75, 53, 0.21],
        [3, 53, 0.27],
      ]),
    );
    await layer(
      "skipJack",
      0.56,
      hook.map(([s, p, d]) => [s, p, Math.min(0.35, d)]),
    );
  } else if (id === "highline") {
    await layer(
      "overpass",
      0.79,
      [29, 37, 32, 39].flatMap((p, i) => [0.5, 1.5, 2.5, 3.5].map((s): Hit => [i * 4 + s, p, 0.42])),
    );
    await layer("nightVista", 0.47, [[0, 53, 3.92]]);
    await layer("festivalFlags", 0.47, [
      [4, 49, 3.91],
      [8, 56, 3.94],
      [12, 51, 3.89],
    ]);
    await layer("beaconLine", 0.63, hook);
    await layer("amberRain", 0.32, [
      [7.25, 77, 0.25],
      [7.5, 80, 0.25],
      [7.75, 84, 0.23],
      [15.5, 82, 0.26],
    ]);
  } else {
    await layer("summerEngine", 0.73, [
      [0, 29, 3.85],
      [4, 37, 3.87],
      [8, 32, 3.85],
      [12, 39, 3.78],
    ]);
    await layer(
      "cloudLifts",
      0.55,
      [53, 60, 63, 68].map((p) => [0, p, 3.95]),
    );
    await layer("dayglowStack", 0.62, [
      [4, 49, 3.93],
      [8, 56, 3.91],
    ]);
    await layer(
      "ribbonChop",
      0.55,
      [51, 58, 63, 67].map((p) => [12, p, 3.85]),
    );
    await layer("auroraRush", 0.51, hook);
  }
  const { files } = await project.renderWav({
    path: join(out, id + ".wav"),
    bitDepth: "float32",
    dither: "none",
    end: { bar: 5 },
    tailSeconds: 1.5,
  });
  const { truePeakDbfs, integratedLufs } = files[0]!;
  console.log(id, truePeakDbfs, integratedLufs);
  if (!(truePeakDbfs < -1 && integratedLufs > -32)) throw new Error("Check mix levels for " + id);
}

await scene("tidalGrid", 140);
await scene("criticalMass", 150);
await scene("highline", 128);
await scene("chromeBounce", 126);
await scene("openSky", 150);
