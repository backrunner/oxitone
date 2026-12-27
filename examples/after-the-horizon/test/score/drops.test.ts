import { expect, it } from "vitest";
import { dropPhrases, form } from "../../src/score/form.js";
import { dB, DRUM_GROUP_TRIM_DB } from "../../src/mix/gain-staging.js";
import { SNARE_LIFT_DB } from "../../src/mix/drum-buses.js";
import { createDubstepSong } from "../../src/song.js";
import { dropMelody, type MelodicKind } from "../../src/score/themes.js";
import { at, events, lane, laneCurves, score } from "../helpers/score.js";

const melodic = dropPhrases.filter(({ kind }) => kind !== "cutup");
const rack = [
  "Maw · talking growl",
  "Razor · scream",
  "Chainsaw · tearing saws",
  "Piston · metal stabs",
  "Chip · pulse arpeggio",
];

it("states the hook in Drop I and the final chorus, answers it higher and saves the top note for the climax", () => {
  const s = createDubstepSong().snapshot();
  const lead = score(s, "Lead · horizon theme");
  for (const { start, kind } of melodic)
    expect(lead.find((c) => c.bar === start)!.notes).toEqual(dropMelody(kind as MelodicKind));
  expect(lead.find((c) => c.bar === form.finale)!.notes).toEqual(lead.find((c) => c.bar === form.dropI)!.notes);
  const top = (bar: number) => Math.max(...lead.find((c) => c.bar === bar)!.notes.map((n) => n.pitch));
  expect([top(form.dropI), top(form.dropI + 8), top(form.finale + 8)]).toEqual([83, 85, 88]);

  // A mono lead slides when two notes overlap. No phrase may ever hold three.
  const line = events(s, "Lead · horizon theme");
  for (const [i, n] of line.entries())
    expect(line.slice(i + 2).every((later) => later.t >= n.t + n.duration)).toBe(true);
});

it("plays one mono sine with a quiet octave under both drops and ducks it at every kick and backbeat", () => {
  const s = createDubstepSong().snapshot();
  const curves = laneCurves(s, "Sub · short kick duck", "level");
  const gain = (beat: number) => curves.reduce((value, c) => value * at(c.points, beat), 1);
  const sub = s.channels.find((c) => c.name === "Foundation · pure mono sub")!;
  expect(sub.instrument.parameters).toMatchObject({ "sub.level": 1, "sub.wave": 0, "sub.octave": 0, "oscA.octave": 1 });
  expect(sub.instrument.parameters["oscA.level"]).toBeLessThan(0.3);
  expect(sub.mixerChannelId).toBe(s.mixerChannels.find((b) => b.name === "Sub · short kick duck")!.id);
  const drops = (name: string) =>
    events(s, name).filter((n) => dropPhrases.some(({ start }) => n.t >= start * 4 && n.t < (start + 8) * 4));
  for (const n of drops("Kick")) expect(gain(n.t), `kick at ${n.t}`).toBeLessThan(0.2);
  for (const n of drops("Half-time snare")) expect(gain(n.t), `snare at ${n.t}`).toBeLessThan(0.5);
});

it("keeps both saw stacks at written pitch and expands the octave layer in the final chorus", () => {
  const s = createDubstepSong().snapshot();
  const sky = s.channels.find((c) => c.name === "Sky · wide supersaw")!.instrument.parameters;
  expect(sky["oscA.octave"] ?? 0).toBe(0);
  expect(sky["oscB.octave"] ?? 0).toBe(0);
  expect(sky["oscB.detune"]).toBeGreaterThan(sky["oscA.detune"]!);
  const halo = score(s, "Supersaw · octave shimmer");
  const voices = (bar: number) => halo.find((clip) => clip.bar === bar)!.notes.filter((n) => n.start === 0).length;
  expect(voices(form.dropI)).toBe(2);
  expect(voices(form.finale)).toBe(2);
  expect(voices(form.finale + 2)).toBe(3);
});

it("lets the rack reply only where the bassline rests in the melodic phrases", () => {
  const s = createDubstepSong().snapshot();
  const bassline = events(s, "Bassline · harmonic weight");
  const chords = events(s, "Supersaw chords");
  const replies = rack
    .flatMap((name) => events(s, name))
    .filter((n) => n.t < form.dropII * 4 || n.t >= form.finale * 4);
  expect(replies.length).toBeGreaterThan(20);
  for (const { start, kind } of melodic)
    for (let pos = 0; pos < 8; pos++) {
      const bar = start + pos;
      const inBar = (n: { t: number }) => Math.floor(n.t / 4) === bar;
      const own = replies.filter(inBar);
      // Every second bar belongs to the hook alone, and so does the last bar of the song's drops.
      expect(own.length > 0, `bar ${bar}`).toBe(pos % 2 === 1 && !(kind === "climax" && pos === 7));
      if (!own.length) continue;
      const first = Math.min(...own.map((n) => n.t));
      expect(first).toBeGreaterThan(bar * 4 + 2);
      for (const n of [...bassline, ...chords].filter(inBar)) expect(n.t + n.duration).toBeLessThanOrEqual(first);
    }
});

it("opens the last chorus with the arpeggio and adds the octave lead on D", () => {
  const s = createDubstepSong().snapshot();
  const bars = (name: string) => [...new Set(score(s, name).map((c) => c.bar))];
  expect(bars("Lead · octave layer")).toEqual([form.dropI + 8, form.finale, form.finale + 8]);
  expect(bars("Orbit · final arpeggio")).toEqual(Array.from({ length: 8 }, (_, i) => form.finale + i * 2));
  const end = form.finale * 4;
  const arpeggio = events(s, "Orbit · final arpeggio");
  expect(arpeggio.every((n) => Number.isInteger(n.t * 4))).toBe(true);
  const first = (name: string) => events(s, name).find((n) => n.t >= end)!.t;
  expect(first("Lead · octave layer")).toBe(end + 8);
  for (const { start } of dropPhrases) expect(events(s, "Crash").map((n) => n.t)).toContain(start * 4);
});

it("groups the kit, keys the growls from the kick and ends the master on clipper, maximizer and limiter", () => {
  const s = createDubstepSong().snapshot();
  const bus = (name: string) => s.mixerChannels.find((m) => m.name === name)!;
  const group = bus("Drums · glue");
  for (const name of [
    "Kick · detector",
    "Snare · backbeat",
    "Tops · hats and cymbals",
    "Fills · toms and ghost snares",
    "Percussion · rim click",
  ]) {
    expect(bus(name).masterSendRatio).toBe(0);
    // The snare sends at unity, the kick under it, and the others at the group's trim below that.
    const below = name.startsWith("Kick") ? 0 : DRUM_GROUP_TRIM_DB;
    const ratio = dB(name.startsWith("Snare") ? 0 : -SNARE_LIFT_DB - below);
    expect(bus(name).sends.find((send) => send.destinationId === group.id)!.ratio).toBeCloseTo(ratio, 9);
  }
  expect(bus("Kick · detector").sends).toContainEqual({
    destinationId: bus("Growl rack · kick sidechain").id,
    ratio: 1,
    sidechain: true,
  });
  expect(bus("Sub · short kick duck").inserts.at(-1)).toMatchObject({
    pluginId: "oxitone.utility",
    parameters: { mono: 1 },
  });
  expect(
    bus("Master")
      .inserts.slice(-4)
      .map((i) => i.pluginId),
  ).toEqual(["oxitone.utility", "oxitone.clipper", "oxitone.maximizer", "oxitone.limiter"]);
  // A dry/wet mix would sum the dry signal with the phase-shifted crossover output. `depth` sets the amount instead.
  const multiband = s.mixerChannels
    .flatMap((m) => m.inserts)
    .filter((i) => i.pluginId === "oxitone.multiband-dynamics");
  expect(multiband).toHaveLength(2);
  expect(multiband.every((i) => i.mix === undefined)).toBe(true);
});

it("keeps the saw stack open through both answers and hands the turns to the bass", () => {
  const s = createDubstepSong().snapshot();
  const tone = lane(s, "Sky · wide supersaw", "filter.cutoff");
  const chords = events(s, "Supersaw chords");
  for (const { start, kind } of dropPhrases) {
    for (let i = 0; i < 32; i++) expect(20 * 1000 ** tone(start * 4 + i)).toBeGreaterThan(11000);
    if (kind === "cutup") continue;
    const backbeat = (start + 3) * 4 + 2;
    const stabs = chords.filter((n) => n.t >= backbeat - 2 && n.t < backbeat + 2);
    expect(stabs.length).toBeGreaterThan(0);
    expect(stabs.every((n) => n.t + n.duration <= backbeat)).toBe(true);
  }
  expect(20 * 1000 ** tone(form.buildII * 4)).toBeCloseTo(520);
});

it("gives the arpeggio of the last chorus rests for the snare and the high lead", () => {
  const s = createDubstepSong().snapshot();
  const arp = events(s, "Orbit · final arpeggio");
  expect(new Set(arp.map((n) => n.velocity)).size).toBeGreaterThan(3);
  for (const n of arp) {
    const beat = n.t % 4;
    expect(beat).toBeGreaterThanOrEqual(0.5);
    expect(beat + n.duration <= 2 || beat >= 2.5).toBe(true);
  }
  const high = events(s, "Lead · horizon theme").find((n) => n.pitch === 88)!;
  expect(arp.every((n) => n.t + n.duration <= high.t || n.t >= high.t + high.duration)).toBe(true);
});

it("resolves the final build suspension to G sharp in the pluck, voice and exposed upbeat", () => {
  const s = createDubstepSong().snapshot();
  for (const end of [form.dropI, form.dropII]) {
    for (const track of ["Orbit · signature pulse", "Voice · build calls", "Lead · horizon theme"]) {
      const pitches = events(s, track)
        .filter((n) => n.t >= (end - 1) * 4 && n.t < end * 4)
        .map((n) => n.pitch % 12);
      expect(pitches).toContain(8);
      expect(pitches).not.toContain(9);
    }
  }
});

it("clears the returning lead's G#5 in the upper saws and arpeggio", () => {
  const s = createDubstepSong().snapshot();
  const start = form.finale * 4;
  const lead = events(s, "Lead · horizon theme");
  const turns = lead.filter((n) => n.pitch === 80 && n.t >= start && n.t < start + 24);
  expect(turns.map((n) => n.t - start)).toEqual([7, 18.5]);
  for (const [track, shift] of [
    ["Supersaw · octave shimmer", 12],
    ["Orbit · final arpeggio", 0],
  ] as const) {
    const notes = events(s, track);
    for (const turn of turns) {
      // With legato the next attack takes the mono voice while the old key is still down.
      const change = lead.find((n) => n.t > turn.t)!;
      const end = Math.min(turn.t + turn.duration, change.t);
      const during = notes.filter((n) => n.t < end && n.t + n.duration > turn.t);
      expect(during.every((n) => n.pitch + shift !== 81)).toBe(true);
    }
  }
});
