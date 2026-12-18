/** Disposable projects used by the native panel capture and gesture tests. */
import { instruments } from "./catalog.mjs";
import { writeSample } from "./sample-source.mjs";

export async function prepareSample(root) {
  return writeSample(root, "tone.wav", (t) => (8000 / 32767) * Math.sin(t * Math.PI * 440) * Math.exp(-3 * t));
}

const voices = {
  sampler: "sampler(sample, { rootKey: 60, amp: { attack: 0.005, decay: 0.25, sustain: 0.6, release: 0.4 } })",
  multisampler:
    "multisampler([{ sample, rootKey: 48, keyRange: [36, 59], velocityRange: [1, 64] }, { sample, rootKey: 60, keyRange: [36, 59], velocityRange: [65, 127] }, { sample, rootKey: 72, keyRange: [60, 84] }])",
  drumkit: `drumkit([
      { sample, rootKey: 36, role: 'kick' },
      { sample, rootKey: 37, role: 'perc' },
      { sample, rootKey: 38, role: 'snare', velocityRange: [1, 84] },
      { sample, rootKey: 38, role: 'snare', velocityRange: [85, 127] },
      { sample, rootKey: 40, role: 'tom' },
      { sample, rootKey: 42, role: 'hat', chokeGroup: 1 },
      { sample, rootKey: 46, role: 'hat', chokeGroup: 1 },
      { sample, rootKey: 47, role: 'cymbal' },
    ])`,
  slicer: "slicer(sample, { slices: { grid: 8 }, triggerNote: 36 })",
  additive: "additive({ partials: 32, formant: { center: 1400, depth: 0.65 } })",
  noise:
    "whiteNoise({ width: 0.9, filter: { type: 'bandpass', cutoff: 320, resonance: 0.35, lowCutHz: 120 }, sweep: { toHz: 11800, beats: 16, curve: 0.3, fade: 0.7 }, drift: { cutoff: 4, pan: 0.2 } })",
};

export function effectSettings(name, live) {
  if (name === "eq") return { "band1.gainDb": 3, "band2.gainDb": -5, "band3.gainDb": 4, "band4.gainDb": 2 };
  if (name === "filter") return { cutoffHz: 1000 };
  if (live && name === "loudness") return { historySeconds: 5 };
  if (live && ["vectorscope", "oscilloscope"].includes(name)) return { gainDb: 5 };
  return {};
}

// Distinct immutable sample references share a tiny PCM fixture. The extra
// kick deliberately uses the first resource, matching a velocity-layered kit.
function mappedInstrument(name) {
  if (name === "drumkit")
    return `drumkit([
        ...bank.map((voice, i) => ({
          sample: voice, rootKey: i + 36, role: ["kick","snare","tom","hat","cymbal","perc"][i % 6],
        })),
        { sample: bank[0], rootKey: 60, role: "kick" },
      ])`;
  return `multisampler(bank.map((voice, i) => ({
      sample: voice, rootKey: 26 + i * 4, keyRange: [24 + i * 4, 27 + i * 4],
    })))`;
}

export function panelProject(name, hash, { bank = false, graphEditing = false }) {
  const instrument = instruments.includes(name);
  const selected = bank ? mappedInstrument(name) : (voices[name] ?? "wavetable()");
  const asset =
    "{ assetUri: './tone.wav', sha256: '" + hash + "', format: 'wav', sampleRate: 48000, channels: 1, frames: 48000n }";
  const parameters = effectSettings(name, false);
  return [
    "import { Project, Pattern, chord, wavetable, additive, whiteNoise, sampler, multisampler, drumkit, slicer } from '@oxitone/core';",
    "const project = new Project({ name: " + JSON.stringify(name) + " });",
    "const sample = project.addSample(" + asset + ");",
    ...(bank ? ["const bank = Array.from({ length: 24 }, () => project.addSample(" + asset + "));"] : []),
    "const keys = project.addChannel({ name: 'Keys', instrument: " + selected + " });",
    "const other = project.addChannel({ name: 'Second instance', instrument: " +
      (graphEditing && instrument ? selected : "wavetable()") +
      " });",
    "const fx = { pluginId: 'oxitone." +
      (instrument ? "filter" : name) +
      "', pluginVersion: '1.0.0', " +
      (name === "convolver" ? "resources: { impulse: sample.id }, " : "") +
      "parameters: " +
      JSON.stringify(parameters) +
      " };",
    "keys.addEffect(fx); other.addEffect(fx);",
    "project.addTrack('Phrase').use(keys).add(chord(60, 'major')).at({ bar: 1 });",
    "export default project;",
  ].join("\n");
}
