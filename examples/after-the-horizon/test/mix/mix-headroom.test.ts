import { expect, it } from "vitest";
import { BUS_TRIM_DB, channelStage, dB, DRUM_GROUP_TRIM_DB, MIX_BUS_DB, STAGE } from "../../src/mix/gain-staging.js";
import { RACK_DRIVE_DB } from "../../src/mix/master-chain.js";
import { dropStarts, form, seams } from "../../src/score/form.js";
import { createDubstepSong } from "../../src/song.js";
import { at, laneCurves } from "../helpers/score.js";

const snapshot = createDubstepSong().snapshot();
const bus = (name: string) => snapshot.mixerChannels.find((channel) => channel.name === name)!;
const plugins = (name: string) => bus(name).inserts.map((insert) => insert.pluginId);

it("trims each group back to the level its processing was tuned for", () => {
  for (const [name, group] of [
    ["Chords · rhythmic duck", "chords"],
    ["Hook · center", "lead"],
    ["Bassline · harmonic foundation", "bassline"],
    ["Mid bass · kick sidechain", "growl"],
    ["Harmony · sustained inner voices", "inner"],
    ["Piano · close and hall pairs", "piano"],
    ["Kick · detector", "kick"],
    ["Snare · backbeat", "snare"],
    ["Tops · hats and cymbals", "tops"],
    ["Build · snare roll", "build"],
  ] as const)
    expect(bus(name).inserts[0], name).toMatchObject({
      pluginId: "oxitone.utility",
      parameters: { gainDb: BUS_TRIM_DB[group] },
    });
  // Every bus that feeds the master does so at the same send, so the balance of the mix is the faders'.
  const feeding = snapshot.mixerChannels.filter((m) => m.id !== "mix_master" && m.masterSendRatio !== 0);
  expect(feeding.length).toBeGreaterThan(12);
  for (const m of feeding) expect(m.masterSendRatio, m.name).toBeCloseTo(dB(MIX_BUS_DB), 9);
});

it("gives each fader the level its stages lost when they began to pass a centred signal at unity", () => {
  const stage = (pluginId: string, pan: number) => channelStage({ pan, instrument: { pluginId } } as never);
  expect(stage("oxitone.wavetable", 0)).toBeCloseTo(STAGE, 9);
  // A sampled voice is a stage of its own.
  expect(stage("oxitone.drumkit", 0)).toBeCloseTo(STAGE * STAGE, 9);
  // Panned, the louder side stays at unity, which the equal-power law had at its own gain.
  expect(stage("oxitone.wavetable", 0.3)).toBeCloseTo(Math.sin((1.3 * Math.PI) / 4), 9);
  expect(stage("oxitone.multisampler", -0.3)).toBeCloseTo(Math.sin((1.3 * Math.PI) / 4) * STAGE, 9);
});

it("soft clips individual hits and pitched peaks before their group ceilings", () => {
  for (const name of ["Kick · detector", "Snare · backbeat", "Mid bass · kick sidechain"])
    expect(bus(name).inserts.find((i) => i.pluginId === "oxitone.clipper")).toMatchObject({ parameters: { mode: 1 } });
  expect(bus("Drums · glue").inserts.at(-1)).toMatchObject({ pluginId: "oxitone.clipper", parameters: { mode: 0 } });
  for (const [name, driveDb] of [
    ["Chords · rhythmic duck", 0.5],
    ["Hook · center", 1.5],
  ] as const) {
    expect(bus(name).inserts.at(-2)).toMatchObject({
      pluginId: "oxitone.clipper",
      parameters: { mode: 1, driveDb, outputDb: -driveDb },
    });
    expect(plugins(name).at(-1)).toBe("oxitone.limiter");
  }
  expect(plugins("Bassline · harmonic foundation").at(-1)).toBe("oxitone.limiter");
});

it("keys only the three bass compressors from the kick and keeps both growl ceilings independent", () => {
  const sub = bus("Sub · short kick duck");
  const growl = bus("Mid bass · kick sidechain");
  const rack = bus("Growl rack · kick sidechain");
  const keys = snapshot.mixerChannels.flatMap((m) =>
    m.sends.filter((s) => s.sidechain).map((s) => ({ from: m.name, to: s.destinationId, ratio: s.ratio })),
  );
  expect(keys).toHaveLength(3);
  for (const [target, threshold, highpass] of [
    [sub, -13, 40],
    [growl, -12, 65],
    [rack, -12, 65],
  ] as const) {
    expect(keys).toContainEqual({ from: "Kick · detector", to: target.id, ratio: 1 });
    const compressors = target.inserts.filter((i) => i.pluginId === "oxitone.compressor");
    expect(compressors).toHaveLength(1);
    const settings = compressors[0]!.parameters;
    expect(settings).toMatchObject({
      thresholdDb: threshold - DRUM_GROUP_TRIM_DB,
      ratio: 4,
      sidechainHighpassHz: highpass,
    });
    expect(settings.attackMs).toBeLessThanOrEqual(1);
    expect(settings.releaseMs).toBeLessThan(50);
    // An external key would also drive a limiter on this bus.
    expect(target.inserts.map((i) => i.pluginId)).not.toContain("oxitone.limiter");
  }
  expect(sub.inserts.at(-1)).toMatchObject({ pluginId: "oxitone.utility", parameters: { mono: 1 } });
  for (const target of [growl, rack]) {
    const ceiling = target.inserts.at(-1)!;
    expect(ceiling).toMatchObject({ pluginId: "oxitone.maximizer", parameters: { character: 0 } });
    expect(ceiling.parameters.thresholdDb).toBe(ceiling.parameters.ceilingDb);
  }
});

it("overlaps the supersaw and vowel in the mids before the shared kick duck", () => {
  // A filter, crossover or all-pass after a clipper grows the flattened peaks back.
  expect(plugins("Growl rack · kick sidechain")).toEqual([
    "oxitone.clipper",
    "oxitone.compressor",
    "oxitone.maximizer",
  ]);
  expect(bus("Growl rack · kick sidechain").inserts[0]).toMatchObject({
    parameters: { mode: 1, driveDb: RACK_DRIVE_DB },
  });
  const rack = bus("Growl rack · kick sidechain");
  const voices = snapshot.channels.filter((c) => c.mixerChannelId === rack.id);
  expect(voices.map((c) => c.name)).toEqual(["Growl · talk", "Growl · supersaw"]);
  const saw = voices[1]!;
  expect(saw.effectChain[0]).toMatchObject({ pluginId: "oxitone.filter", parameters: { mode: 1, cutoffHz: 440 } });
  const mid = saw.effectChain.find((fx) => fx.pluginId === "oxitone.eq")!.parameters;
  expect(mid["band2.freqHz"]!).toBeGreaterThan(800);
  expect(mid["band2.freqHz"]!).toBeLessThan(1800);
  expect(mid["band2.gainDb"]!).toBeGreaterThan(0);
  expect(saw.effectChain.at(-1)).toMatchObject({ pluginId: "oxitone.distortion", parameters: { mode: 0 } });
  expect(saw.effectChain.at(-1)!.mix!).toBeLessThan(1);
  // These static settings are for the chorus. Drop II automates the mode, drive and EQ.
  const talk = voices[0]!.effectChain;
  const order = talk.map((fx) => fx.pluginId);
  expect(order.slice(0, 3)).toEqual(["oxitone.filter", "oxitone.eq", "oxitone.distortion"]);
  expect(order.indexOf("oxitone.multiband-dynamics")).toBeGreaterThan(order.indexOf("oxitone.distortion"));
  expect(order.at(-2)).toBe("oxitone.spreader");
  expect(talk.at(-1)).toMatchObject({ pluginId: "oxitone.clipper", parameters: { mode: 0 } });
  const cuts = talk.filter((fx) => fx.pluginId === "oxitone.filter").map((fx) => fx.parameters.cutoffHz!);
  expect(cuts).toHaveLength(2);
  for (const hz of cuts) expect(hz).toBeGreaterThan(82);
  const eq = talk.findIndex((fx) => fx.pluginId === "oxitone.eq");
  expect(eq).toBeLessThan(talk.findIndex((fx) => fx.pluginId === "oxitone.distortion"));
  for (const band of ["band2", "band3"]) {
    expect(talk[eq]!.parameters[`${band}.q`]).toBeGreaterThanOrEqual(4);
    expect(talk[eq]!.parameters[`${band}.gainDb`]).toBeGreaterThanOrEqual(18);
  }
});

it("blends in peak control for each drop and clears it before the piano", () => {
  for (const [name, effect, wet] of [
    ["Chords · rhythmic duck", "oxitone.clipper", 0.48],
    ["Hook · center", "oxitone.clipper", 0.36],
    ["Sub · short kick duck", "oxitone.compressor", 1],
  ] as const) {
    const slot = plugins(name).indexOf(effect);
    expect(bus(name).inserts[slot]!.mix).toBe(0);
    const { interpolation, points } = laneCurves(snapshot, name, `insert.${slot}.mix`)[0]!;
    expect(interpolation).toBe("smooth");
    expect(at(points, 0)).toBe(0);
    for (const [i, start] of dropStarts.entries()) {
      expect(at(points, start * 4 - 0.25)).toBe(0);
      expect(at(points, start * 4)).toBeCloseTo(wet);
      expect(at(points, seams[i]! * 4 - 0.75)).toBeCloseTo(wet);
      expect(at(points, seams[i]! * 4 - 0.25)).toBe(0);
      expect(at(points, seams[i]! * 4 + 1)).toBe(0);
    }
  }
});

it("releases the scored sub dip early while the kick detector controls the tail", () => {
  const curves = laneCurves(snapshot, "Sub · short kick duck", "level");
  const dips = curves.find(({ points }) => points.some((p) => p.value < 0.1))!;
  for (const bar of dropStarts) {
    expect(at(dips.points, bar * 4)).toBeCloseTo(0.08);
    expect(at(dips.points, bar * 4 + 0.33)).toBeCloseTo(1);
  }
});

it("balances the melodic groups with compressors rather than limiters alone", () => {
  for (const name of ["Chords · rhythmic duck", "Hook · center", "Strings and plucked instruments"])
    expect(
      plugins(name).some((id) => id === "oxitone.compressor" || id === "oxitone.bus-compressor"),
      name,
    ).toBe(true);
});

it("controls the low mids dynamically and only tames peaks in the upper spectrum", () => {
  const master = bus("Master").inserts;
  expect(plugins("Master")).toEqual([
    "oxitone.filter",
    "oxitone.dynamic-eq",
    "oxitone.spectral-balancer",
    "oxitone.bus-compressor",
    "oxitone.utility",
    "oxitone.maximizer",
    "oxitone.limiter",
  ]);
  const eq = master[1]!.parameters;
  expect(eq["band2.freqHz"]).toBe(280);
  expect(eq["band2.gainDb"]).toBeGreaterThan(-1);
  expect(eq["band2.thresholdDb"]).toBe(-27.5);
  for (const band of [1, 2, 3, 4]) expect(eq[`band${band}.dynDb`]).toBeLessThan(0);
  const spectral = master[2]!.parameters;
  expect(spectral).toMatchObject({ mode: 0, profile: 1, focusLowHz: 600, focusHighHz: 12500 });
  expect(spectral.amount).toBeGreaterThan(0);
  expect(spectral.amount).toBeLessThan(0.25);
});

it("preserves dry transients and leaves the safety limiter above the linked maximizer", () => {
  const master = bus("Master").inserts;
  const glue = master.find((insert) => insert.pluginId === "oxitone.bus-compressor")!.parameters;
  expect(glue).toMatchObject({ stereoLink: 1, autoRelease: 1, parallelMix: 0.7 });
  expect(glue.attackMs).toBeGreaterThanOrEqual(40);
  expect(glue.sidechainHpHz).toBeGreaterThanOrEqual(100);
  expect(master.at(-2)!.parameters).toMatchObject({ character: 0, stereoLink: 1, releaseMs: 75 });
  // The limiter's ceiling sits above the maximizer's, so it only catches what the maximizer lets past.
  expect(master.at(-1)!.parameters.ceilingDb).toBeGreaterThan(master.at(-2)!.parameters.ceilingDb!);
  expect(master.at(-1)!.parameters.ceilingDb).toBeLessThanOrEqual(-1);
});

it("leaves every reverb return at its natural width", () => {
  // The reverb already returns two unrelated channels. Widening them further puts the tail out of
  // phase, and it would cancel on a mono speaker.
  const reverbs = snapshot.mixerChannels.flatMap((channel) =>
    channel.inserts.filter((insert) => insert.pluginId === "oxitone.reverb"),
  );
  expect(reverbs.length).toBeGreaterThanOrEqual(4);
  for (const reverb of reverbs) expect(reverb.parameters.width ?? 1).toBeLessThanOrEqual(1);
});

it("backs off the maximizer input only around the sustained sub", () => {
  const slot = plugins("Master").indexOf("oxitone.utility");
  const [trim] = laneCurves(snapshot, "Master", `insert.${slot}.parameter.gainDb`);
  const gain = (beat: number) => 48 * at(trim!.points, beat) - 24;
  expect(gain(form.dropI * 4)).toBeCloseTo(0);
  expect(gain(form.dropII * 4 - 1)).toBeCloseTo(0);
  expect(gain(form.dropII * 4)).toBeCloseTo(-1.4);
  expect(gain(form.finale * 4 - 1)).toBeCloseTo(-1.4);
  expect(gain(form.finale * 4 + 1)).toBeCloseTo(0);
});
