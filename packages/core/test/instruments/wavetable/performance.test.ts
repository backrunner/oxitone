import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import {
  createWavetableChannelPreset,
  loadPreset,
  savePreset,
  validatePreset,
  wavetable,
  type WavetableOptions,
} from "../../../src/index.js";

const invalid = expect.objectContaining({ code: "InvalidProject" });
const pcm = Array.from({ length: 1024 }, (_, i) => Math.sin((i * Math.PI) / 64));
const audio = { pcm, sampleRate: 48000, rootHz: 375 };

it("encodes independent layers and expression routes without changing the preset base", () => {
  const synth = wavetable({
    oscA: {
      source: { mode: "extract", pcm, sampleRate: 48000 },
      spectralWarp: { stretch: 1.7 },
      warp2: { mode: "sync", amount: 0.14 },
    },
    oscB: { source: { mode: "spectral", ...audio } },
    oscC: { source: { mode: "granular", ...audio, grainMs: 48 }, level: 0.35 },
    modulation: [
      { source: "pressure", target: "warp2A", amount: 0.7 },
      { source: "slide", target: "positionB", amount: 0.9 },
      { source: "bend", target: "pan", amount: 0.3 },
    ],
    performance: { bendRange: 12, arp: { order: "played", stepBeats: 0.25, octaves: 2 } },
  });
  expect(synth.parameters).toMatchObject({
    "mod.0.source": 15,
    "mod.0.target": 24,
    "mod.1.source": 16,
    "mod.2.source": 17,
  });
  expect(synth.state).toMatchObject({
    version: 1,
    oversampling: 1,
    layers: { oscB: { source: { mode: "spectral" } }, oscC: { source: { grainMs: 48 } } },
    performance: { bendRange: 12 },
  });
  const preset = createWavetableChannelPreset("tidalWub");
  expect(() => validatePreset({ ...preset, instrument: synth })).not.toThrow();
});

it("rejects conflicting sources, bad performance data and unavailable insert targets", () => {
  for (const bad of [
    { oscB: { source: { mode: "granular", ...audio }, frames: [pcm] } },
    { oscA: { source: { mode: "spectral", ...audio }, warp2: { mode: "sync", amount: 0.5 } } },
    { oscC: { source: { mode: "extract", ...audio }, bank: "growl" } },
    { oscA: { source: { mode: "extract", ...audio, pcm: [1, 0] } } },
    { oscA: { source: { mode: "spectral", ...audio, pcm: [...pcm, NaN] } } },
    { oscB: { spectralWarp: { stretch: 8 } } },
    { performance: { stereo: { left: [0], right: [0, 1] } } },
    { performance: { arp: { order: "up", stepBeats: 0 } } },
    { performance: { buses: [{ sends: [1, 1, 1, 1] }] } },
    { performance: { insertMacros: [{ macro: 5, slot: 0, parameter: "driveDb", from: 0, to: 12 }] } },
  ])
    expect(() => wavetable(bad as WavetableOptions)).toThrowError(invalid);
  const patch = createWavetableChannelPreset("tidalWub", {
    performance: { insertMacros: [{ macro: 1, slot: 0, parameter: "driveDb", from: 2, to: 16 }] },
  });
  expect(() => validatePreset(patch)).not.toThrow();
  for (const link of [{ slot: 6 }, { parameter: "unknown" }, { to: 39 }, { parameter: "mode", to: 1 }]) {
    const bad = structuredClone(patch);
    const state = bad.instrument.state as { performance: { insertMacros: object[] } };
    Object.assign(state.performance.insertMacros[0]!, link);
    expect(() => validatePreset(bad)).toThrowError(invalid);
  }
});

it("round trips Oxitone state and leaves invalid input and recovery files intact", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-performance-"));
  try {
    const patch = createWavetableChannelPreset("porcelainTines", {
      oscA: { source: { mode: "extract", sampleRate: 48000, pcm } },
      performance: { keyRatio: 0.25 },
    });
    const output = join(dir, "keys.oxitonepreset.json");
    await savePreset(patch, output);
    const original = await readFile(output);
    expect((await loadPreset(output)).preset).toEqual(patch);
    for (const state of [
      { layers: { oscA: { source: { mode: "extract", sampleRate: 48000, pcm: Array(4096).fill(0) } } } },
      { layers: { oscC: { source: { mode: "spectral", ...audio, path: "/private/unsupported" } } } },
      { performance: { arp: { order: "played", stepBeats: 0.125, steps: [] } } },
      { performance: { unknown: true } },
      { performance: { stereo: null } },
    ]) {
      const bad = { ...patch, instrument: { ...patch.instrument, state: { version: 1, oversampling: 1, ...state } } };
      await expect(savePreset(bad, output)).rejects.toMatchObject({ code: "InvalidProject" });
      expect(await readFile(output)).toEqual(original);
    }
    for (const [name, data] of [
      ["foreign.vital", '{"settings":{},"preset_name":"foreign"}'],
      ["foreign.fxp", "CcnK\\0"],
      ["foreign.SerumPreset", "invalid"],
    ] as const) {
      const path = join(dir, name);
      await writeFile(path, data);
      await expect(loadPreset(path)).rejects.toMatchObject({ code: "InvalidProject" });
      expect(await readFile(path, "utf8")).toBe(data);
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
