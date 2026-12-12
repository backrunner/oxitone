import { expect, it } from "vitest";
import { dropPhrases, form } from "../../src/score/form.js";
import { dB, DRUM_GROUP_TRIM_DB } from "../../src/mix/gain-staging.js";
import { createDubstepSong } from "../../src/song.js";
import { dropMelody } from "../../src/score/themes.js";
import { events, lane, score } from "../helpers/score.js";

const growls = ["Growl · yoi replies", "Growl · wub replies", "Growl · screech accents"];

it("states the hook in Drop I and the final chorus, answers it higher and saves the top note for the climax", () => {
  const s = createDubstepSong().snapshot();
  const lead = score(s, "Lead · horizon theme");
  for (const phrase of dropPhrases)
    expect(lead.find((c) => c.bar === phrase.start)!.notes).toEqual(dropMelody(phrase.kind));
  expect(lead.find((c) => c.bar === form.finale)!.notes).toEqual(lead.find((c) => c.bar === form.dropI)!.notes);
  const top = (bar: number) => Math.max(...lead.find((c) => c.bar === bar)!.notes.map((n) => n.pitch));
  expect([top(form.dropI), top(form.dropI + 8), top(form.finale + 8)]).toEqual([83, 85, 88]);

  // A mono lead slides when two notes overlap. No phrase may ever hold three.
  const line = events(s, "Lead · horizon theme");
  for (const [i, n] of line.entries())
    expect(line.slice(i + 2).every((later) => later.t >= n.t + n.duration)).toBe(true);
});

it("gives every second bar of the heavy phrase to the growl basses, one voice at a time", () => {
  const s = createDubstepSong().snapshot();
  const spoken = growls.flatMap((name) => events(s, name)).sort((a, b) => a.t - b.t);
  for (const [i, n] of spoken.entries()) {
    const next = spoken[i + 1];
    if (next) expect(n.t + n.duration).toBeLessThanOrEqual(next.t);
  }
  const lead = events(s, "Lead · horizon theme");
  const sub = events(s, "Sub");
  const chords = events(s, "Supersaw chords");
  const bass = events(s, "Bassline · harmonic weight");
  for (let pos = 0; pos < 8; pos++) {
    const from = (form.dropII + pos) * 4,
      inBar = <T extends { t: number }>(notes: T[]) => notes.filter((n) => n.t >= from && n.t < from + 4);
    if (pos % 2 === 0) {
      expect(inBar(spoken)).toEqual([]);
      expect(inBar(lead).length).toBeGreaterThan(0);
      continue;
    }
    // The lead has finished its call, and the sine re-articulates with every syllable.
    expect(lead.every((n) => n.t + n.duration <= from || n.t >= from + 4)).toBe(true);
    expect(inBar(spoken).length).toBeGreaterThanOrEqual(3);
    expect(inBar(chords)).toEqual([]);
    expect(inBar(spoken).every((n) => n.t + n.duration <= from + 1.85 || n.t >= from + 2.25)).toBe(true);
    const syllables = (notes: typeof sub) => inBar(notes).map((n) => [n.t, n.duration, n.pitch % 12]);
    expect(syllables(sub)).toEqual(syllables(spoken));
    expect(inBar(sub).every((n) => n.pitch >= 28 && n.pitch <= 38)).toBe(true);
    const accents = inBar(bass);
    expect(accents).toHaveLength(2);
    for (const accent of accents) {
      const sine = inBar(sub).find((n) => n.t === accent.t)!;
      expect(accent.pitch).toEqual(sine.pitch + 12);
      expect(accent.duration).toBeLessThanOrEqual(Math.min(0.5, sine.duration));
    }
  }
  // Each sentence has its own rhythm.
  const rhythms = [1, 3, 5, 7].map((pos) =>
    spoken
      .filter((n) => Math.floor(n.t / 4) === form.dropII + pos)
      .map((n) => n.t % 4)
      .join(),
  );
  expect(new Set(rhythms).size).toBe(4);
  const reply = sub.filter((n) => n.t >= form.dropII * 4 && n.t < form.finale * 4);
  expect(reply.some((n) => n.duration < 0.25)).toBe(true);
  expect(reply.at(-1)!.t + reply.at(-1)!.duration).toBeLessThan(form.finale * 4 - 0.5);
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
  expect(voices(form.finale)).toBe(3);
});

it("lets the bass reply only where the bassline rests in the melodic phrases", () => {
  const s = createDubstepSong().snapshot();
  const bassline = events(s, "Bassline · harmonic weight");
  const replies = growls
    .flatMap((name) => events(s, name))
    .filter((n) => Math.floor(n.t / 4) < form.dropII || n.t >= form.finale * 4);
  expect(replies.length).toBeGreaterThan(20);
  for (const reply of replies) {
    const bar = Math.floor(reply.t / 4);
    const first = Math.min(...replies.filter((n) => Math.floor(n.t / 4) === bar).map((n) => n.t));
    for (const n of bassline.filter((n) => Math.floor(n.t / 4) === bar))
      expect(n.t + n.duration).toBeLessThanOrEqual(first);
  }
  // Timbre is scored too: a vowel per yoi note and a wobble rate per wub note, both as step automation.
  for (const [channel, parameterId, name] of [
    ["Growl · yoi", "macro1", "Growl · yoi replies"],
    ["Growl · wub", "lfo.rateHz", "Growl · wub replies"],
  ] as const) {
    const id = s.channels.find((c) => c.name === channel)!.id;
    const lane = s.automation.find((a) => a.target.entityId === id && a.target.parameterId === parameterId)!;
    expect(lane.source).toMatchObject({ kind: "curve", interpolation: "step" });
    const points = (lane.source as { points: unknown[] }).points;
    expect(points).toHaveLength(events(s, name).length + 1);
  }
});

it("adds the octave lead, the arpeggio and the ride only where the chorus is at its fullest", () => {
  const s = createDubstepSong().snapshot();
  const bars = (name: string) => [...new Set(score(s, name).map((c) => c.bar))];
  expect(bars("Lead · octave layer")).toEqual([form.dropI + 8, form.finale, form.finale + 8]);
  expect(bars("Orbit · final arpeggio")).toEqual(Array.from({ length: 8 }, (_, i) => form.finale + i * 2));
  const ride = events(s, "Ride and crash layer").filter((n) => n.pitch === 51);
  expect(ride.length).toBeGreaterThan(40);
  expect(ride.every((n) => n.t >= form.finale * 4 && n.t < form.reprise * 4)).toBe(true);
  for (const { start } of dropPhrases) expect(events(s, "Crash").map((n) => n.t)).toContain(start * 4);
});

it("groups the kit, keys the mid bass from the kick and ends the master on maximizer and limiter", () => {
  const s = createDubstepSong().snapshot();
  const bus = (name: string) => s.mixerChannels.find((m) => m.name === name)!;
  const group = bus("Drums · glue");
  for (const name of [
    "Kick · detector",
    "Snare · backbeat",
    "Tops · hats and cymbals",
    "Fills · toms and ghost snares",
    "Percussion · hands and sticks",
  ]) {
    expect(bus(name).masterSendRatio).toBe(0);
    // Kick and snare leave their clippers lower and send at unity; the others send that much less.
    const ratio = name.startsWith("Kick") || name.startsWith("Snare") ? 1 : dB(-DRUM_GROUP_TRIM_DB);
    expect(bus(name).sends.find((send) => send.destinationId === group.id)!.ratio).toBeCloseTo(ratio, 9);
  }
  expect(bus("Kick · detector").sends).toContainEqual({
    destinationId: bus("Mid bass · kick sidechain").id,
    ratio: 1,
    sidechain: true,
  });
  expect(bus("Sub · short kick duck").inserts.at(-1)).toMatchObject({
    pluginId: "oxitone.utility",
    parameters: { mono: 1 },
  });
  expect(
    bus("Master")
      .inserts.slice(-3)
      .map((i) => i.pluginId),
  ).toEqual(["oxitone.utility", "oxitone.maximizer", "oxitone.limiter"]);
  // A dry/wet mix would sum the dry signal with the phase-shifted crossover output. `depth` sets the amount instead.
  const multiband = s.mixerChannels
    .flatMap((m) => m.inserts)
    .filter((i) => i.pluginId === "oxitone.multiband-dynamics");
  expect(multiband).toHaveLength(3);
  expect(multiband.every((i) => i.mix === undefined)).toBe(true);
});

it("keeps the saw stack open through both answers and hands the turns to the bass", () => {
  const s = createDubstepSong().snapshot();
  const tone = lane(s, "Sky · wide supersaw", "filter.cutoff");
  const chords = events(s, "Supersaw chords");
  for (const { start, kind } of dropPhrases) {
    for (let i = 0; i < 32; i++) expect(20 * 1000 ** tone(start * 4 + i)).toBeGreaterThan(11000);
    if (kind === "heavy") continue;
    const backbeat = (start + 3) * 4 + 2;
    const stabs = chords.filter((n) => n.t >= backbeat - 2 && n.t < backbeat + 2);
    expect(stabs.length).toBeGreaterThan(0);
    expect(stabs.every((n) => n.t + n.duration < backbeat)).toBe(true);
  }
  expect(20 * 1000 ** tone(form.buildII * 4)).toBeCloseTo(520);
});

it("gives the bell and the pluck distinct answers with rests for the snare and high lead", () => {
  const s = createDubstepSong().snapshot();
  const bell = events(s, "Star · bell answers");
  expect(bell.length).toBeGreaterThan(0);
  expect(bell.every((n) => n.t >= form.dropI * 4 && n.t < form.breakdown * 4)).toBe(true);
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
