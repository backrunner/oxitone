/** Create the exact editable project opened by both native gallery captures. */
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { title, instruments, visualizers } from "./catalog.mjs";
import { effectSettings } from "./project.mjs";
import { exampleSamples } from "./sample-source.mjs";
import { phrase } from "./phrase.mjs";

const galleryKeys = `wavetable({
  oscA: { bank: "feltTine", position: 0.34, phaseSpread: 0.15 },
  oscB: { wave: "triangle", morphTo: "glass", position: 0.37, pitch: 12 },
  mix: 0.13,
  filter: { cutoff: 3400, resonance: 0.08 },
})`;

const sources = {
  wavetable: galleryKeys,
  additive: `additive({
  partials: 32, formant: { center: 1400, depth: 0.65 },
})`,
  noise: `whiteNoise({
  width: 0.9,
  filter: { type: "bandpass", cutoff: 320, resonance: 0.35, lowCutHz: 120 },
  sweep: { toHz: 11800, beats: 16, curve: 0.3, fade: 0.7 },
  drift: { cutoff: 4, pan: 0.2 },
})`,
  sampler: `sampler(cobalt, {
  rootKey: 60, amp: { attack: 0.005, decay: 0.25, sustain: 0.6, release: 0.4 },
})`,
  slicer: "slicer(pocket, { slices: { grid: 8 }, triggerNote: 36 })",
  multisampler: `multisampler([
  { sample: soft, rootKey: 48, keyRange: [36, 59], velocityRange: [1, 64] },
  { sample: hard, rootKey: 60, keyRange: [36, 59], velocityRange: [65, 127] },
  { sample: glass, rootKey: 72, keyRange: [60, 84] },
])`,
  drumkit: `drumkit([
  { sample: kick, rootKey: 36, role: "kick" },
  { sample: rim, rootKey: 37, role: "perc" },
  { sample: snare, rootKey: 38, role: "snare", velocityRange: [1, 84], tuneSemitones: -2 },
  { sample: snare, rootKey: 38, role: "snare", velocityRange: [85, 127] },
  { sample: tom, rootKey: 40, role: "tom" },
  { sample: closed, rootKey: 42, role: "hat", chokeGroup: 1 },
  { sample: openHat, rootKey: 46, role: "hat", chokeGroup: 1 },
  { sample: crash, rootKey: 47, role: "cymbal" },
], {
  kick: { level: 1.08 }, snare: { level: 0.85 }, hat: { level: 0.61 },
  tom: { level: 0.79 }, perc: { level: 0.62 }, cymbal: { level: 0.72 }, tone: 0.25,
})`,
};

// Show an audible setting for controls whose neutral curve would conceal their role.
const galleryExamples = {
  "dynamic-eq": {
    "band1.gainDb": 3,
    "band1.dynDb": -5,
    "band2.gainDb": -2,
    "band2.dynDb": -4,
    "band3.gainDb": 4,
    "band3.dynDb": -7,
    "band4.gainDb": 2,
    "band4.dynDb": 2,
  },
  convolver: { highpassHz: 160, lowpassHz: 7600, predelayMs: 18 },
  isolator: { lowGainDb: -7, midGainDb: 3, highGainDb: -4, highpassHz: 55, lowpassHz: 12200 },
  balance: { balance: -0.17, pan: 0.24, width: 1.21, phaseAmount: 0.32, phaseHz: 460 },
  spreader: { width: 1.46, bassMonoHz: 160, amount: 0.42 },
  utility: { width: 0.45, gainDb: -2 },
  "spectral-balancer": { profile: 1, amount: 0.63, focusLowHz: 105, focusHighHz: 12400 },
  "transient-shaper": { attackDb: 4, sustainDb: -6, outputDb: -3 },
};

function addEffect(id) {
  const controls = Object.hasOwn(galleryExamples, id)
    ? galleryExamples[id]
    : effectSettings(id, visualizers.includes(id));
  const extra = id === "convolver" ? ", { resources: { impulse: room.id } }" : "";
  const parameters = Object.keys(controls).length ? ", " + JSON.stringify(controls, null, 2) : "";
  return `channel.addEffect(effectPlugin("oxitone.${id}"${parameters}${extra}));\n`;
}

function source(id, samples, before) {
  const instrument = instruments.includes(id);
  const scope = instrument ? id : "wavetable";
  const api = scope === "noise" ? "whiteNoise" : scope;
  const voice = instrument ? sources[id] : "wavetable({ oscA: { unison: 3, detune: 7, spread: 0.65 } })";
  const channel = { drumkit: "Drums", slicer: "Break", noise: "Sweep" }[id] ?? "Keys";
  const level = id === "noise" ? 0.21 : instrument ? 0.58 : 0.52;
  const imports = ["Pattern", "Project", api];
  if (!instrument) imports.push("effectPlugin");
  return `import { ${imports.join(", ")} } from "oxitone";

const project = new Project({ name: "${title(id)}", seed: 392 });
project.setTempo(120);

${samples}const sound = ${voice};
const channel = project.addChannel({ name: "${channel}", level: ${level}, instrument: sound });
${instrument ? "" : [...before, id].map(addEffect).join("")}
${phrase(id)}
export default project;
`;
}

export async function createExample(id, root, cli, before = []) {
  const load = (file) => import(pathToFileURL(join(cli, "dist", file)).href);
  const { createProject } = await load("project-cmd/init.js");
  const { packProject } = await load("source/index.js");
  const directory = join(root, id);
  await createProject(directory, "Oxitone " + title(id));
  const samples = await exampleSamples(directory, id);
  await writeFile(join(directory, "src/song.ts"), source(id, samples, before));
  return packProject(directory);
}
