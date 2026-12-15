import { mkdtemp, readFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { expect, it } from "vitest";
import {
  createNoiseChannelPreset,
  noise,
  noisePreset,
  noisePresetEffects,
  Pattern,
  Project,
  validatePreset,
  type NoiseOptions,
  type NoisePresetId,
} from "../../../src/index.js";

it("maps sweep and drift controls, preserves preset settings on partial edits and rejects invalid input", () => {
  const rise = createNoiseChannelPreset("edmWhiteRiser", { sweep: { beats: 8, fade: 1 } });
  expect(rise.instrument.parameters).toMatchObject({
    "sweep.enabled": 1,
    "sweep.beats": 8,
    "sweep.toHz": 11800,
    "sweep.fade": 1,
    "filter.lowCutHz": 145,
  });
  expect(noisePreset("edmWhiteRiser").parameters["sweep.beats"]).toBe(16);
  expect(noisePreset("edmWhiteRiser", { sweep: { enabled: false } }).parameters["sweep.enabled"]).toBe(0);
  const wind = noisePreset("distantWind", { drift: { pan: 0 }, filter: { type: "off" } });
  expect(wind.parameters).toMatchObject({
    "drift.pan": 0,
    "drift.cutoff": 17,
    "filter.type": 3,
    "filter.lowCutHz": 95,
  });
  for (const options of [
    { sweep: { beats: 0 } },
    { sweep: { toHz: 21000 } },
    { sweep: { curve: 1.1 } },
    { sweep: { fade: -2 } },
    { sweep: { seconds: 4 } },
    { drift: { level: NaN } },
    { drift: { pan: -1 } },
    { drift: { rateHz: 0 } },
    { filter: { lowCutHz: 2400 } },
  ]) {
    expect(() => noise(options as NoiseOptions)).toThrowError(expect.objectContaining({ code: "InvalidProject" }));
  }
  rise.instrument.parameters["sweep.beats"] = 65;
  expect(() => validatePreset(rise)).toThrowError(expect.objectContaining({ code: "InvalidProject" }));
  const invalid = expect.objectContaining({ code: "InvalidProject" });
  expect(() => noisePreset("edmWhiteRiser", { sweep: false as never })).toThrowError(invalid);
  expect(() => createNoiseChannelPreset("distantWind", { drift: null as never })).toThrowError(invalid);
  expect(() => noisePresetEffects("unknown" as never)).toThrowError(invalid);
});

// The first difference weights treble. Dividing by signal energy cancels gain fades.
function brightness(wav: Buffer, start: number, frames: number) {
  let energy = 0,
    high = 0;
  for (let i = start; i < start + frames; i++) {
    const offset = 44 + 8 * i;
    const x = wav.readFloatLE(offset);
    energy += x * x;
    high += (x - wav.readFloatLE(offset - 8)) ** 2;
  }
  expect(energy / frames).toBeGreaterThan(1e-7);
  return high / energy;
}

async function render(id: NoisePresetId, bpm: number, path: string, options: NoiseOptions) {
  const project = new Project({ sampleRate: 48000, blockSize: 128 });
  project.setTempo(bpm);
  const channel = project.addChannel({ instrument: noisePreset(id, options), level: 0.6 });
  project
    .addTrack()
    .use(channel)
    .add(
      new Pattern({
        lengthBeats: 4,
        notes: [{ pitch: 60, start: 0, duration: 4, velocity: 1 }],
      }),
    )
    .at({ bar: 1 });
  const report = await project.renderWav({ path, bitDepth: "float32", dither: "none", end: { bar: 2 } });
  expect(report.files[0]!.truePeakDbfs).toBeLessThan(-1);
  const wav = await readFile(path);
  expect(wav.toString("ascii", 36, 40)).toBe("data");
  expect(wav.readUInt16LE(20)).toBe(3);
  return wav;
}

it("renders genuine upward and downward spectral motion through the native plugin at two tempos", async () => {
  const dir = await mkdtemp(join(tmpdir(), "noise-motion-"));
  try {
    for (const bpm of [90, 160]) {
      const beat = (48000 * 60) / bpm;
      const path = join(dir, "sweep.wav");
      const rise = await render("edmWhiteRiser", bpm, path, { sweep: { beats: 4 } });
      const fall = await render("whiteImpactFall", bpm, path, { sweep: { beats: 4 } });
      const ratio = (wav: Buffer) => brightness(wav, 3 * beat, beat / 2) / brightness(wav, beat / 2, beat / 2);
      expect(ratio(rise)).toBeGreaterThan(5);
      expect(ratio(fall)).toBeLessThan(0.15);
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

it("drift changes the atmosphere without losing reproducibility", async () => {
  const dir = await mkdtemp(join(tmpdir(), "noise-drift-"));
  try {
    const wind = (options: NoiseOptions) => render("distantWind", 120, join(dir, "wind.wav"), options);
    const a = await wind({});
    expect(brightness(a, 60000, 12000)).toBeGreaterThan(0);
    expect(a.equals(await wind({}))).toBe(true);
    expect(a.equals(await wind({ drift: { cutoff: 0, level: 0, pan: 0 } }))).toBe(false);
    expect(a.equals(await wind({ seed: 123 }))).toBe(false);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
