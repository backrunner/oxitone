import { mkdtemp, readFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { expect, it } from "vitest";
import {
  applyPreset,
  createWavetableChannelPreset,
  listWavetablePresets,
  loadPreset,
  Pattern,
  Project,
  savePreset,
  validatePreset,
  wavetable,
  wavetablePreset,
  wavetablePresetEffects,
} from "../../../src/index.js";

it("discovers distinct sounds with four connected macros per style", () => {
  const styles = ["lofi", "dubstep", "brostep", "house", "progressiveHouse", "futureHouse", "futureBass"] as const;
  const voices = new Set<string>();
  for (const genre of styles) {
    const sounds = listWavetablePresets({ genre });
    expect(sounds.length).toBeGreaterThanOrEqual(4);
    for (const { id, category, macroNames } of sounds) {
      expect(listWavetablePresets({ genre, category }).some((s) => s.id === id)).toBe(true);
      expect(macroNames).toHaveLength(4);
      const wet = createWavetableChannelPreset(id);
      expect(wet.effectChain.length).toBeGreaterThan(0);
      expect(wet.instrument).toEqual(wavetablePreset(id));
      const parameters = wet.instrument.parameters;
      const sources = Object.keys(parameters)
        .filter((k) => k.endsWith(".source"))
        .map((k) => parameters[k]);
      expect(sources).toEqual(expect.arrayContaining([9, 10, 11, 12]));
      expect(voices.has(JSON.stringify(parameters))).toBe(false);
      voices.add(JSON.stringify(parameters));
    }
  }
  expect(() => wavetablePresetEffects("unknown" as never)).toThrowError(
    expect.objectContaining({ code: "InvalidProject" }),
  );
});

it("merges oscillator and filter overrides while keeping the factory patch independent", () => {
  const preset = createWavetableChannelPreset("ratchetJaw", {
    oscC: { pitch: 7 },
    filter2: { cutoff: 1345 },
    macros: [0.5, 0.1, 0.8, 0.3],
  });
  expect(preset.instrument.parameters).toMatchObject({
    "oscC.pitch": 7,
    "oscC.octave": 2,
    "filter2.cutoff": 1345,
    "filter2.routing": 3,
    "mod.0.source": 13,
    "mod.4.target": 19,
    "mod.6.source": 14,
    macro3: 0.8,
  });
  preset.effectChain[0]!.parameters.driveDb = 0;
  const fresh = createWavetableChannelPreset("ratchetJaw");
  expect(fresh.effectChain[0]!.parameters.driveDb).toBeGreaterThan(0);
  expect(fresh.instrument.parameters["oscC.pitch"]).toBeUndefined();
  expect(fresh.instrument.state).toEqual({ version: 1, oversampling: 4 });
});

it("persists custom cycles, tempo curves, effects and quality and rejects bad state atomically", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-frames-"));
  try {
    const cycle = Array.from({ length: 64 }, (_, i) => Math.sin((i * Math.PI) / 32));
    const patch = createWavetableChannelPreset("terraceStab", {
      oscC: { bank: "pair", frames: [cycle, cycle.map((x) => x ** 3)] },
      oversampling: 2,
      lfo3: { points: [0, 0.8, 0.3, -0.8], beats: 0.5 },
      modulation: [{ source: "lfo3", target: "positionC", amount: 0.85 }],
    });
    const path = join(dir, "chord.oxitonepreset.json");
    await savePreset(patch, path);
    const loaded = await loadPreset(path);
    const project = new Project({ sampleRate: 48000, blockSize: 128, seed: 73 });
    project.setTempo(124);
    const channel = project.addChannel({ instrument: wavetable() });
    project
      .addTrack()
      .use(channel)
      .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 53, start: 0, duration: 0.65, velocity: 0.81 }] }))
      .at({ bar: 1 });
    await applyPreset(project, channel, patch);
    const a = join(dir, "a.wav"),
      b = join(dir, "b.wav");
    const report = await project.renderWav({ path: a, bitDepth: "float32", dither: "none" });
    expect(report.files[0]!.truePeakDbfs).toBeGreaterThan(-32);
    expect(report.files[0]!.truePeakDbfs).toBeLessThan(-1);
    channel.instrument = wavetable();
    await applyPreset(project, channel, loaded.preset);
    await project.renderWav({ path: b, bitDepth: "float32", dither: "none" });
    expect((await readFile(a)).equals(await readFile(b))).toBe(true);
    const before = project.snapshot();
    const bytes = await readFile(path);
    patch.instrument.state = { version: 2, oversampling: 4 };
    expect(() => validatePreset(patch)).toThrowError(expect.objectContaining({ code: "InvalidProject" }));
    await expect(applyPreset(project, channel, patch)).rejects.toMatchObject({ code: "InvalidProject" });
    await expect(savePreset(patch, path)).rejects.toMatchObject({ code: "InvalidProject" });
    expect(project.snapshot()).toEqual(before);
    expect((await readFile(path)).equals(bytes)).toBe(true);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
