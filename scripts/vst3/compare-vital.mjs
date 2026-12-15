/** Offline only. Uses public VST3 controls on a user-selected instrument. No preset files or state. */
import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Project, Pattern, wavetable } from "../../packages/core/dist/index.js";
import { listVst3Classes, registerVst3Plugin, vst3Config } from "../../packages/vst3/dist/index.js";

const bundle = process.env.OXITONE_VITAL_VST3;
assert(bundle, "Set OXITONE_VITAL_VST3 to the trusted local Vital or Vial VST3 bundle");
const host = { hostPath: resolve(process.env.OXITONE_VST3_HOST_PATH ?? "target/release/oxitone-vst3-host") };
const source = { bundlePath: resolve(bundle), allowPlugins: "any" };
const inventory = await listVst3Classes(source, host);
const selected = inventory.classes.find((c) => /^(Vital|Vial)$/i.test(c.name));
assert(selected, "Expected Vital or its open source Vial build");
const out = resolve(process.argv[2] ?? "target/examples/vital-ab");
await mkdir(out, { recursive: true });
const reports = [];
for (const test of ["saw", "stack", "pluck"]) {
  const stack = test === "stack";
  const pluck = test === "pluck";
  const notes = (stack ? [53, 60, 63, 68] : pluck ? [60, 67, 70, 65] : [33, 57, 69, 93]).map((pitch, i) => ({
    pitch,
    start: stack ? 0 : i * 2,
    duration: stack ? 7.5 : 1.8,
    velocity: 0.75,
  }));
  const amp = { attack: 0.001, decay: 0.32, sustain: pluck ? 0 : 1, release: 0.09 };
  const options = {
    oscA: {
      wave: "saw",
      morphTo: "saw",
      unison: stack ? 7 : 1,
      phaseSpread: stack ? 1 : 0,
      detune: 20,
      spread: 1,
      level: 0.5,
    },
    oversampling: 2,
    performance: { wideUnison: stack },
    mix: 0,
    filter: { type: "off" },
    filterEnvelope: { amount: 0 },
    amp: { ...amp, decayCurve: pluck ? -0.34 : 0 },
    level: 0.36,
  };
  const quartic = (seconds) => seconds ** 0.25 / 2.37842;
  const controls = {
    "Oscillator 1 Phase Randomization": stack ? 1 : 0,
    "Oscillator 1 Unison Voices": stack ? 6 / 15 : 0,
    "Oscillator 1 Detune Power": 0.5,
    "Oscillator 1 Detune Range": 2 / 48,
    "Oscillator 1 Unison Detune": Math.sqrt(0.1),
    "Envelope 1 Attack": quartic(amp.attack),
    "Envelope 1 Decay": quartic(amp.decay),
    "Envelope 1 Decay Power": 0.5,
    "Envelope 1 Sustain": amp.sustain,
    "Envelope 1 Release": quartic(amp.release),
    "Envelope 1 Release Power": 0.5,
    Volume: 0.55,
  };
  // Freeze the original control setting as a third render of the same score.
  const baseline = { ...options, filter: { cutoff: 20000, resonance: 0 }, performance: { wideUnison: false }, amp };
  for (const engine of ["reference", "oxitone", "baseline"]) {
    const project = new Project({ seed: 117, sampleRate: 48000, blockSize: 128 });
    project.setTempo(120);
    const settings = engine === "baseline" ? baseline : options;
    let instrument = wavetable(settings);
    if (engine === "reference") {
      const plugin = await registerVst3Plugin(
        project,
        {
          ...source,
          classId: selected.classId,
          expectedHash: inventory.sha256,
        },
        host,
      );
      const parameters = {};
      for (const [name, value] of Object.entries(controls)) {
        const parameter = plugin.parameters.find((p) => p.label === name);
        assert(parameter, "Missing control " + name);
        parameters[parameter.id] = value;
      }
      instrument = vst3Config(plugin, { parameters });
    }
    const channel = project.addChannel({ instrument });
    project
      .addTrack()
      .use(channel)
      .add(new Pattern({ lengthBeats: 8, notes }))
      .at({ bar: 1 });
    const path = join(out, test + "-" + engine + ".wav");
    const result = await project.renderWav({
      path,
      bitDepth: "float32",
      dither: "none",
      end: { bar: 3 },
      tailSeconds: 0.3,
    });
    const { integratedLufs, truePeakDbfs } = result.files[0];
    console.log(engine, test, integratedLufs, truePeakDbfs);
    assert(Number.isFinite(integratedLufs) && integratedLufs > -65 && truePeakDbfs < -0.5);
    reports.push({
      engine,
      test,
      notes,
      settings: engine === "reference" ? controls : settings,
      integratedLufs,
      truePeakDbfs,
    });
  }
}
await writeFile(
  join(out, "reports.json"),
  JSON.stringify({ selected, sha256: inventory.sha256, reports }, null, 2) + "\n",
);
