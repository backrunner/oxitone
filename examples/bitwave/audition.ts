// Compare only the instrument color. All variants share the notes, patches and track mix.
import { join } from "node:path";
import {
  createEngine,
  dispose,
  getPluginDiagnostics,
  instrumentPlugin,
  Pattern,
  Project,
  registerOxp,
  renderWav,
} from "oxitone";
import { resolveProjectOxp } from "oxitone/oxp";
import { bitwaveBank, starHop } from "./src/song.ts";

const root = import.meta.dirname;
const resolved = await resolveProjectOxp(root);
const engine = createEngine({
  sampleRate: 48000,
  blockSize: 128,
  audioBackend: "simulated",
  loadBuiltins: false,
  allowPlugins: "any",
});
const variants = [
  ["star-hop", {}],
  ["star-hop-analog", { warmth: 0.9, driveDb: 11, toneHz: 4200 }],
  ["star-hop-bitcrush", { crush: 0.72, bits: 4, crushHz: 8400 }],
] as const;

// Two bars per preset, with the last eighth left clear for release and filter tails.
async function soloPatches() {
  const project = new Project({ name: "Bitwave Color", sampleRate: 48000, blockSize: 128 });
  project.setTempo(120);
  const { patch, bitwave } = await bitwaveBank();
  type Phrase = [start: number, pitch: number | number[], duration: number][];
  async function solo(id: string, bar: number, level: number, phrase: Phrase) {
    const instrument = instrumentPlugin(bitwave, await patch(id));
    const channel = project.addChannel({ name: id, instrument, level });
    const notes = phrase.flatMap(([start, pitches, duration]) =>
      [pitches].flat().map((pitch) => ({ start, pitch, duration, velocity: 0.85 })),
    );
    project
      .addTrack(id)
      .use(channel)
      .add(new Pattern({ lengthBeats: 8, notes }))
      .at({ bar });
  }
  await solo("velvet", 1, 0.69, [
    [0, 69, 0.7],
    [0.75, 72, 0.22],
    [1, 76, 1.24],
    [2.5, 79, 0.4],
    [3, 76, 0.72],
    [4, 74, 0.43],
    [4.5, 72, 0.42],
    [5, 69, 0.68],
    [5.75, 67, 0.2],
    [6, 69, 1.42],
  ]);
  await solo("ember", 3, 1.22, [
    [0, 33, 0.66],
    [0.75, 33, 0.18],
    [1.5, 45, 0.38],
    [2, 40, 0.7],
    [3, 43, 0.32],
    [3.5, 40, 0.26],
    [4, 38, 0.7],
    [5, 36, 0.39],
    [5.5, 31, 0.28],
    [6, 33, 1.32],
  ]);
  await solo("pixel", 5, 0.86, [
    [0, [57, 64, 72], 0.94],
    [1.5, [60, 67, 76], 0.8],
    [2.75, 79, 0.32],
    [3.25, 76, 0.48],
    [4, [55, 62, 71], 0.95],
    [5.5, 72, 0.35],
    [6, [57, 64, 69], 1.28],
  ]);
  await solo("grit", 7, 1.02, [
    [0, 57, 1.9],
    [2, 60, 1.4],
    [3.5, 64, 0.43],
    [4, 55, 1.9],
    [6, 57, 1.48],
  ]);
  return project;
}

function renderMatched(name: string, project: Project) {
  const path = join(root, "target", name + ".wav");
  const render = () => renderWav(engine, project.snapshot(), { path, bitDepth: "float32", dither: "none" });
  const initial = render().files[0]!;
  const target = -17;
  project.master.level = 10 ** ((target - initial.integratedLufs) / 20);
  const report = render();
  const file = report.files[0]!;
  console.log(file, "Graph latency", report.graphLatencyFrames);
  if (Math.abs(file.integratedLufs - target) > 0.1 || file.truePeakDbfs > -1) {
    throw new Error(`Unexpected loudness or peak in ${name}`);
  }
}

try {
  for (const registration of resolved.registerOptions) registerOxp(engine, registration);
  renderMatched("color-patches", await soloPatches());
  for (const [name, color] of variants) renderMatched(name, await starHop(color));
  if (getPluginDiagnostics(engine).some((p) => p.faults > 0)) throw new Error("Bitwave reported processor faults");
} finally {
  dispose(engine);
}
