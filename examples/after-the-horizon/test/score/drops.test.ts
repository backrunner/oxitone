import { expect, it } from "vitest";
import { dropPhrases, form } from "../../src/score/form.js";
import { dB, DRUM_GROUP_TRIM_DB } from "../../src/mix/gain-staging.js";
import { createDubstepSong } from "../../src/song.js";
import { dropMelody } from "../../src/score/themes.js";
import { at, events, lane, laneCurves, score } from "../helpers/score.js";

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

it("gives Drop II its own mono fundamental and quiet second harmonic with kick ducking", () => {
  const s = createDubstepSong().snapshot();
  const curves = laneCurves(s, "Sub · short kick duck", "level");
  const gain = (beat: number) => curves.reduce((value, c) => value * at(c.points, beat), 1);
  // All eight bars share a clear half-beat after the first kick.
  const betweenKicks = (bar: number) => gain(bar * 4 + 0.5);
  const sub = s.channels.find((c) => c.name === "Pressure · mono sub")!;
  expect(sub.instrument.parameters).toMatchObject({
    "sub.level": 1,
    "sub.wave": 0,
    "sub.octave": 0,
    "oscA.wavetable": 0,
    "oscA.octave": 1,
    "oscA.level": 0.24,
    "oscB.level": 0,
  });
  expect(sub.mixerChannelId).toBe(s.mixerChannels.find((b) => b.name === "Sub · short kick duck")!.id);
  const unity = betweenKicks(form.dropI);
  expect(betweenKicks(form.finale) / unity).toBeCloseTo(dB(4));
  expect(betweenKicks(form.finale + 2)).toBeLessThan(betweenKicks(form.finale));
  expect(betweenKicks(form.finale + 4)).toBeCloseTo(unity);
  for (let bar = form.dropII; bar < form.finale; bar++) {
    expect(betweenKicks(bar) / unity).toBeCloseTo(dB(4.4));
    expect(gain(bar * 4 + 2) / betweenKicks(bar)).toBeCloseTo(0.28);
    expect(gain(bar * 4)).toBeLessThan(betweenKicks(bar) * 0.1);
  }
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

it("lets the bass reply only where the bassline rests in the melodic phrases", () => {
  const s = createDubstepSong().snapshot();
  const bassline = events(s, "Bassline · harmonic weight");
  const replies = [...growls, "Growl · talking bass"]
    .flatMap((name) => events(s, name))
    .filter((n) => Math.floor(n.t / 4) < form.dropII || n.t >= form.finale * 4);
  expect(replies.length).toBeGreaterThan(20);
  for (const reply of replies) {
    const bar = Math.floor(reply.t / 4);
    const first = Math.min(...replies.filter((n) => Math.floor(n.t / 4) === bar).map((n) => n.t));
    for (const n of bassline.filter((n) => Math.floor(n.t / 4) === bar))
      expect(n.t + n.duration).toBeLessThanOrEqual(first);
  }
  const vowels = events(s, "Growl · yoi replies");
  const [changes] = laneCurves(s, "Growl · yoi", "macro1");
  expect(changes!.interpolation).toBe("step");
  expect(changes!.points.map((p) => p.beat)).toEqual([0, ...vowels.map((n) => n.t)]);
});

it("carries two plucked eighths into the chorus before adding octave lead and ride on D", () => {
  const s = createDubstepSong().snapshot();
  const bars = (name: string) => [...new Set(score(s, name).map((c) => c.bar))];
  expect(bars("Lead · octave layer")).toEqual([form.dropI + 8, form.finale, form.finale + 8]);
  expect(bars("Orbit · final arpeggio")).toEqual([
    form.finale - 1,
    ...Array.from({ length: 8 }, (_, i) => form.finale + i * 2),
  ]);
  const end = form.finale * 4;
  const arpeggio = events(s, "Orbit · final arpeggio");
  expect(arpeggio.filter((n) => n.t < end).map((n) => n.t - end)).toEqual([-1, -0.5]);
  expect(arpeggio.filter((n) => n.t >= end && n.t < end + 4).every((n) => Number.isInteger(n.t * 2))).toBe(true);
  const first = (name: string) => events(s, name).find((n) => n.t >= end)!.t;
  expect(first("Shaker · sixteenths")).toBeCloseTo(end + 4.006);
  expect(first("Lead · octave layer")).toBe(end + 8);
  const ride = events(s, "Ride and crash layer").filter((n) => n.pitch === 51);
  expect(ride[0]!.t).toBe(end + 8);
  expect(new Set(ride.map((n) => Math.floor(n.t / 4)))).toEqual(
    new Set([2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14].map((i) => form.finale + i)),
  );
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
    if (kind === "undertow") continue;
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
