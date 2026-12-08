import { expect, it } from "vitest";
import { BUS_TRIM_DB, channelStage, dB, MIX_BUS_DB, STAGE } from "../../src/mix/gain-staging.js";
import { createDubstepSong } from "../../src/song.js";

const snapshot = createDubstepSong().snapshot();
const bus = (name: string) => snapshot.mixerChannels.find((channel) => channel.name === name)!;
const plugins = (name: string) => bus(name).inserts.map((insert) => insert.pluginId);

it("trims each group back to the level its processing was tuned for", () => {
  for (const [name, group] of [
    ["Chords · rhythmic duck", "chords"],
    ["Hook · center", "lead"],
    ["Bassline · harmonic foundation", "bassline"],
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

it("holds peaks on the buses that make them, with detectors that read the bus itself", () => {
  // The drum group is clipped where only drums are clipped.
  expect(bus("Drums · glue").inserts.at(-1)).toMatchObject({ pluginId: "oxitone.clipper", parameters: { mode: 0 } });
  // Detuned stacks and the bassline peak far above their average. Each ends in its own limiter.
  for (const name of ["Chords · rhythmic duck", "Hook · center", "Bassline · harmonic foundation"])
    expect(plugins(name).at(-1)).toBe("oxitone.limiter");
  // A sidechain send reaches every detector of its destination. A limiter there would hold the key
  // instead of the bus, so a keyed bus ends in a maximizer, which has no sidechain input.
  const keyed = new Set(
    snapshot.mixerChannels.flatMap((m) => m.sends.filter((s) => s.sidechain).map((s) => s.destinationId)),
  );
  expect(keyed.size).toBeGreaterThan(0);
  for (const id of keyed) {
    const inserts = snapshot.mixerChannels.find((m) => m.id === id)!.inserts;
    expect(inserts.map((i) => i.pluginId)).not.toContain("oxitone.limiter");
    expect(inserts.at(-1)).toMatchObject({ pluginId: "oxitone.maximizer", parameters: { character: 0 } });
    expect(inserts.at(-1)!.parameters.thresholdDb).toBe(inserts.at(-1)!.parameters.ceilingDb);
  }
});

it("balances the melodic groups with compressors rather than limiters alone", () => {
  for (const name of ["Chords · rhythmic duck", "Hook · center", "Strings and plucked instruments"])
    expect(
      plugins(name).some((id) => id === "oxitone.compressor" || id === "oxitone.bus-compressor"),
      name,
    ).toBe(true);
});

it("masters without clipping: glue, maximizer for loudness, limiter for the ceiling", () => {
  const master = bus("Master").inserts;
  const ids = master.map((insert) => insert.pluginId);
  expect(ids).not.toContain("oxitone.clipper");
  // A crossover imager rotates the phase of kick and sub and raises the peaks of the drops.
  expect(ids).not.toContain("oxitone.stereo-imager");
  expect(ids[0]).toBe("oxitone.filter");
  expect(ids).toContain("oxitone.bus-compressor");
  expect(ids.slice(-2)).toEqual(["oxitone.maximizer", "oxitone.limiter"]);
  expect(master.at(-2)!.parameters.character).toBe(0);
  // The limiter's ceiling sits above the maximizer's, so it only catches what the maximizer lets past.
  expect(master.at(-1)!.parameters.ceilingDb).toBeGreaterThan(master.at(-2)!.parameters.ceilingDb!);
  expect(master.at(-1)!.parameters.ceilingDb).toBeLessThanOrEqual(-0.5);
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
