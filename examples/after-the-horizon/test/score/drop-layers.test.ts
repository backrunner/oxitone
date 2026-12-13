import { modulationSources, modulationTargets, wavetableBanks } from "@oxitone/protocol";
import { expect, it } from "vitest";
import { form } from "../../src/score/form.js";
import { harmonyAt } from "../../src/score/harmony.js";
import { createDubstepSong } from "../../src/song.js";
import { events, laneCurves, score } from "../helpers/score.js";

it("keeps the square wobble for the Drop I pickups and hands the final chorus to the talking voice", () => {
  const s = createDubstepSong().snapshot();
  const turns = (start: number) => [3, 11].map((bar) => (start + bar) * 4 + 3.5);
  expect(events(s, "Growl · wub replies").map((n) => n.t)).toEqual(turns(form.dropI));
  const talk = events(s, "Growl · talking bass").filter((n) => n.t >= form.finale * 4);
  expect(talk.map((n) => n.t)).toEqual(turns(form.finale));
  for (const n of talk) expect(n.pitch).toBe(harmonyAt(Math.floor(n.t / 4)).bass);
  // The Drop I patch is fixed: a square modulator and four filter cycles per beat.
  const wub = s.channels.find((c) => c.name === "Growl · wub")!;
  expect(s.automation.filter((lane) => lane.target.entityId === wub.id)).toEqual([]);
  expect(wub.instrument.parameters["lfo.rateHz"]).toBeCloseTo((150 / 60) * 4);
  expect(wavetableBanks[wub.instrument.parameters["oscB.bank"] ?? 0]).toBe("pair");
});

it("drops the growls an octave in the final chorus and folds their fifths into the sub's range", () => {
  const s = createDubstepSong().snapshot();
  for (const name of ["Growl · yoi replies", "Growl · wub replies", "Growl · screech accents"])
    for (const n of events(s, name)) {
      const root = harmonyAt(Math.floor(n.t / 4)).bass;
      if (n.t < form.dropII * 4) expect(n.pitch, name).toBeGreaterThanOrEqual(root + 12);
      // Only the scored octave leap of the vowel rises above D2.
      else expect(n.pitch <= 38 || (name.includes("yoi") && n.pitch === root + 12), `${name} at ${n.t}`).toBe(true);
    }
});

it("fills the drop chords with a filtered sixteen-saw inner voicing and releases it before both exits", () => {
  const s = createDubstepSong().snapshot();
  const layer = s.channels.find((c) => c.name === "Sky · drop supersaw")!;
  expect(layer.mixerChannelId).toBe(s.mixerChannels.find((c) => c.name === "Chords · rhythmic duck")!.id);
  const patch = layer.instrument.parameters;
  expect(patch).toMatchObject({ "oscA.wavetable": 1, "oscA.unison": 16, "filter.type": 0 });
  expect(patch["oscA.detune"]).toBeGreaterThan(patch["oscB.detune"]!);
  expect(patch["filterEnv.amount"]).toBeGreaterThan(0);
  expect(patch["filterEnv.sustain"]).toBeLessThan(1);
  expect(laneCurves(s, layer.name!, "macro1")).toEqual(laneCurves(s, "Sky · wide supersaw", "macro1"));

  const sky = score(s, "Supersaw chords").filter((c) => c.bar !== form.breakdown);
  const core = score(s, "Supersaw · inner triad");
  expect(core.map((c) => c.bar)).toEqual(sky.map((c) => c.bar));
  for (const [i, clip] of core.entries()) {
    const strokes = sky[i]!.notes.filter((n) => n.pitch === harmonyAt(clip.bar).sky[0]);
    expect(clip.notes.map((n) => [n.start, n.duration, n.pitch])).toEqual(
      strokes.flatMap((n) => harmonyAt(clip.bar).inner.map((pitch) => [n.start, n.duration, pitch])),
    );
  }
});

it("keeps a single pulse under a restrained saw stack without clipping the combined waveform", () => {
  const s = createDubstepSong().snapshot();
  const surge = s.channels.find((c) => c.name === "Undertow · Surge")!;
  const patch = surge.instrument.parameters;
  expect(wavetableBanks[patch["oscA.bank"]!]).toBe("supersawCluster");
  expect(patch).toMatchObject({
    "oscA.unison": 5,
    "oscA.detune": 11,
    "oscB.wavetable": 2,
    "oscB.octave": -1,
    "oscB.warpMode": 2,
    "oscB.unison": 1,
  });
  expect(patch["oscA.spread"]!).toBeLessThan(0.5);
  expect(patch["amp.release"]!).toBeLessThanOrEqual(0.015);
  const scan = Object.keys(patch)
    .filter((key) => key.endsWith(".source") && modulationSources[patch[key]!] === "macro1")
    .map((key) => modulationTargets[patch[key.replace(".source", ".target")]!]);
  expect(patch.ring).toBeGreaterThan(0);
  expect(scan).toEqual(expect.arrayContaining(["positionA", "warpB", "ring", "mix", "cutoff"]));
  const effects = surge.effectChain.map((fx) => fx.pluginId);
  expect(effects).toEqual(["oxitone.filter", "oxitone.eq", "oxitone.distortion"]);
  expect(surge.effectChain[0]!.parameters).toMatchObject({ mode: 1, cutoffHz: 71 });
  expect(surge.effectChain.at(-1)).toMatchObject({ mix: 0.8, parameters: { mode: 0, driveDb: 8 } });
  const bassline = s.mixerChannels.find((m) => m.id === surge.mixerChannelId)!;
  const imager = bassline.inserts.find((fx) => fx.pluginId === "oxitone.stereo-imager")!;
  expect(imager.parameters).toMatchObject({ lowHz: 200, lowWidth: 0 });
});

it("broadens the vowel and separates the low mids in Drop II, then restores the pickup rack", () => {
  const s = createDubstepSong().snapshot();
  const talk = s.channels.find((c) => c.name === "Growl · talk")!;
  const setting = (plugin: string, parameter: string, decode: (n: number) => number) => {
    const slot = talk.effectChain.findIndex((fx) => fx.pluginId === `oxitone.${plugin}`);
    const [lane] = laneCurves(s, talk.name!, `insert.${slot}.parameter.${parameter}`);
    expect(lane!.interpolation).toBe("step");
    expect(lane!.points.map((p) => p.beat)).toEqual([0, form.finale * 4]);
    expect(decode(lane!.points[1]!.value)).toBeCloseTo(talk.effectChain[slot]!.parameters[parameter]!);
    return decode(lane!.points[0]!.value);
  };
  for (const peak of ["band2", "band3"]) {
    expect(setting("eq", `${peak}.q`, (v) => 0.1 * 180 ** v)).toBeLessThan(3);
    expect(setting("eq", `${peak}.gainDb`, (v) => v * 48 - 24)).toBeLessThan(16);
  }
  expect(setting("eq", "band1.gainDb", (v) => v * 48 - 24)).toBeGreaterThan(0);
  expect(setting("phaser", "feedback", (v) => 0.9 * v)).toBeLessThan(0.5);
  expect(setting("distortion", "mode", (v) => 3 * v)).toBe(0);
  expect(setting("distortion", "driveDb", (v) => 36 * v)).toBeLessThan(16);
  expect(setting("clipper", "mode", (v) => v)).toBe(1);
  expect(setting("clipper", "driveDb", (v) => 36 * v)).toBeLessThan(8);
  expect(setting("spreader", "amount", (v) => v)).toBeLessThan(0.25);
  const band = "multiband-dynamics";
  expect(setting(band, "lowHz", (v) => 60 * (500 / 60) ** v)).toBeCloseTo(345);
  expect(setting(band, "highHz", (v) => 1000 * 8 ** v)).toBeCloseTo(2650);
  for (const key of ["lowGainDb", "highGainDb"]) expect(setting(band, key, (v) => 36 * v - 18)).toBeGreaterThan(0);
});

it("resets the wide Talk stack before the two chorus pickups while the voice is silent", () => {
  const s = createDubstepSong().snapshot();
  const talk = s.channels.find((c) => c.name === "Growl · talk")!;
  const seam = form.finale * 4;
  const hits = events(s, "Growl · talking bass");
  expect(hits.every((n) => n.t + n.duration < seam || n.t > seam)).toBe(true);
  for (const [key, min, max, wide, narrow] of [
    ["oscA.unison", 1, 16, 5, 2],
    ["oscA.detune", 0, 100, 10, 6],
    ["oscA.spread", 0, 1, 0.35, 0],
    ["oscA.phaseSpread", 0, 1, 0.2, 0.1],
    ["oscA.level", 0, 1, 0.45, 1],
    ["oscB.level", 0, 1, 0.45, 1],
  ] as const) {
    const [lane] = laneCurves(s, talk.name!, key);
    expect(talk.instrument.parameters[key]).toBe(wide);
    expect(lane!.interpolation).toBe("step");
    expect(lane!.points.map((p) => p.beat)).toEqual([0, seam]);
    const [before, after] = lane!.points.map((p) => min + p.value * (max - min));
    expect(before).toBeCloseTo(wide);
    expect(after).toBeCloseTo(narrow);
  }
});
