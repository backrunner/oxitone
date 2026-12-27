import { expect, it } from "vitest";
import { STAGE } from "../../src/mix/gain-staging.js";
import { dropPhrases, dropStarts, form, seams } from "../../src/score/form.js";
import { createDubstepSong } from "../../src/song.js";
import { events, lane, laneCurves, score } from "../helpers/score.js";

/** Every 20 Hz…20 kHz cutoff is automated on a logarithmic 0…1 scale. */
const hertz = (normalized: number) => 20 * 1000 ** normalized;

it("opens the low-pass of the kit as it enters and keeps it open until a drop has landed", () => {
  const s = createDubstepSong().snapshot();
  const bus = (name: string) => s.mixerChannels.find((m) => m.name === name)!;
  const shells = ["Kick · detector", "Snare · backbeat", "Fills · toms and ghost snares", "Percussion · rim click"];
  for (const name of shells) {
    const index = bus(name).inserts.length - 1;
    expect(bus(name).inserts[index]).toMatchObject({
      pluginId: "oxitone.filter",
      parameters: { mode: 0, cutoffHz: 20000 },
    });
    const cutoff = lane(s, name, `insert.${index}.parameter.cutoffHz`);
    expect(hertz(cutoff((form.intro + 4) * 4))).toBeLessThan(400);
    for (const build of [form.buildI, form.buildII]) {
      expect(hertz(cutoff(build * 4))).toBeLessThan(4000);
      expect(hertz(cutoff((build + 4) * 4))).toBeCloseTo(20000, 0);
    }
    // Inside a drop the filter does nothing, and the fill of the last bar and the landing hit stay bright.
    for (const { start } of dropPhrases)
      for (const beat of [start * 4, start * 4 + 16, (start + 8) * 4 - 0.1])
        expect(hertz(cutoff(beat))).toBeCloseTo(20000, 0);
    for (const seam of seams) expect(hertz(cutoff(seam * 4))).toBeCloseTo(20000, 0);
    // The kick that returns at the end of the break is distant, and the reprise groove closes as it fades.
    expect(hertz(cutoff((form.buildII - 4) * 4))).toBeLessThan(800);
    expect(hertz(cutoff((form.reprise + 4) * 4))).toBeLessThan(2000);
  }
  // Hats and cymbals have a gentler low-pass of their own. Below 2 kHz it would remove them.
  const tops = bus("Tops · hats and cymbals");
  const last = tops.inserts.length - 1;
  expect(tops.inserts[last]).toMatchObject({ pluginId: "oxitone.filter", parameters: { mode: 0, slope: 0 } });
  const tone = lane(s, tops.name!, `insert.${last}.parameter.cutoffHz`);
  for (let beat = 0; beat <= form.end * 4; beat += 2) expect(hertz(tone(beat))).toBeGreaterThan(2500);
  expect(hertz(tone((form.intro + 5) * 4))).toBeLessThan(5000);
  for (const { start } of dropPhrases) expect(hertz(tone(start * 4 + 8))).toBeCloseTo(20000, 0);
  // Level is normalized 0…1 for 0…2, and every bus fader carries `STAGE`: this is unity.
  const fader = lane(s, tops.name!, "level"),
    unity = 0.5 * STAGE;
  for (const { start } of dropPhrases) expect(fader(start * 4 + 8)).toBeCloseTo(unity, 9);
  for (const seam of seams) {
    expect(hertz(tone(seam * 4))).toBeCloseTo(20000, 0);
    expect(fader(seam * 4)).toBeCloseTo(unity, 9);
  }
  expect(hertz(tone((form.buildII - 3) * 4))).toBeLessThan(5000);
  expect(hertz(tone((form.reprise + 4) * 4))).toBeLessThan(6000);

  // The group is quieter and sent to the hall only where it sits at a distance.
  const group = bus("Drums · glue");
  const level = lane(s, group.name!, "level");
  const hall = lane(s, group.name!, `send.${bus("Hall · filtered return").id}.ratio`);
  expect(level((form.intro + 4) * 4)).toBeLessThan(0.8 * unity);
  for (const { start } of dropPhrases) {
    expect(level(start * 4 + 8)).toBeCloseTo(unity, 9);
    expect(hall(start * 4 + 8)).toBe(0);
  }
  // The landing hit of a drop is the only full-strength hit that reaches the hall.
  for (const seam of seams) {
    expect(hall(seam * 4 - 0.1)).toBeLessThan(0.02);
    expect(hall(seam * 4)).toBeGreaterThan(0.25);
    expect(hall(seam * 4 + 4)).toBeGreaterThan(0.25);
  }
});

it("lands the drop on the downbeat of the break and brings the pulse back on the bar lines", () => {
  const s = createDubstepSong().snapshot();
  const inBreak = (name: string) => score(s, name).filter((c) => c.bar >= form.breakdown && c.bar < form.buildII);
  const bridge = [0, 1, 2, 3].map((i) => form.buildII - 4 + i);

  // One full kick with both crashes on the bar line, then no drums for eleven bars.
  const kicks = inBreak("Kick");
  expect(kicks.map((c) => c.bar)).toEqual([form.breakdown, ...bridge]);
  expect(kicks[0]!.notes.map((n) => [n.start, n.velocity])).toEqual([[0, 0.95]]);
  for (const name of ["Crash", "Ride and crash layer"])
    expect(events(s, name).some((n) => n.t === form.breakdown * 4 && n.pitch === 49)).toBe(true);
  expect(inBreak("Half-time snare")).toEqual([]);
  expect(inBreak("Toms · phrase fills")).toEqual([]);
  // The fill of the bar before runs to the bar line.
  const fill = events(s, "Toms · phrase fills").filter(
    (n) => n.t >= (form.breakdown - 1) * 4 && n.t < form.breakdown * 4,
  );
  expect(Math.max(...fill.map((n) => n.t))).toBeGreaterThanOrEqual(form.breakdown * 4 - 0.5);
  expect(Math.max(...fill.map((n) => n.t))).toBeLessThan(form.breakdown * 4);

  // The returning kick marks every downbeat and grows. The hats count beats two and four before any offbeat.
  const pulse = kicks.slice(1).map((c) => c.notes);
  expect(pulse.every((notes) => notes.length === 1 && notes[0]!.start === 0)).toBe(true);
  for (const [i, notes] of pulse.entries())
    if (i > 0) expect(notes[0]!.velocity).toBeGreaterThan(pulse[i - 1]![0]!.velocity);
  const hats = inBreak("Hats · pocket");
  expect(hats.map((c) => [c.bar, c.notes.map((n) => n.start)])).toEqual([
    [bridge[1], [3]],
    [bridge[2], [1, 3]],
    [bridge[3], [1, 2, 3, 3.5]],
  ]);

  // Piano and guitar keep every onset on the eighth-note grid and state each bar line.
  const piano = inBreak("Grand Piano · breakdown");
  expect(piano.map((c) => c.bar)).toEqual([0, 1, 2, 3, 4, 5, 6, 7].map((i) => form.breakdown + 2 * i));
  for (const clip of piano) {
    for (const n of clip.notes) expect(Number.isInteger(n.start * 2), `bar ${clip.bar} beat ${n.start}`).toBe(true);
    for (const downbeat of [0, 4]) {
      const struck = clip.notes.filter((n) => n.start === downbeat);
      expect(struck.length).toBeGreaterThanOrEqual(3);
      // Below the melody the firmest stroke of each bar is on its bar line.
      const hands = (notes: typeof clip.notes) =>
        Math.max(...notes.filter((n) => n.velocity < 0.83).map((n) => n.velocity));
      expect(hands(struck)).toBe(hands(clip.notes.filter((n) => n.start >= downbeat && n.start < downbeat + 4)));
      expect(Math.min(...struck.map((n) => n.pitch))).toBeLessThan(50);
    }
  }
  const guitar = inBreak("Clean Guitar · picked answer");
  expect(guitar.map((c) => c.bar)).toEqual(bridge);
  for (const clip of guitar) expect(clip.notes.map((n) => n.start)).toEqual([0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5]);

  // Nothing ducks between the landing and the returning kick, so the tail of the drop is not pumped.
  for (const name of ["Sub · short kick duck", "Hall · filtered return"]) {
    const dips = laneCurves(s, name, "level")
      .flatMap((curve) => curve.points)
      .filter((p) => p.beat > form.breakdown * 4 + 2 && p.beat < bridge[0]! * 4 - 1 && p.value < 0.999);
    expect(dips, name).toEqual([]);
  }
});

it("peels the landing chord away in stages under the piano's F#–E–D", () => {
  const s = createDubstepSong().snapshot();
  const start = form.breakdown * 4;
  const landing = (name: string) => events(s, name).filter((n) => n.t >= start && n.t < start + 4);
  const melody = landing("Grand Piano · breakdown").filter((n) => n.pitch >= 74);
  expect(melody.map((n) => n.pitch)).toEqual([78, 76, 74]);
  const e = melody[1]!.t - start;
  const d = melody[2]!.t - start;
  for (const [name, from, to] of [
    ["Supersaw · octave shimmer", 0, e],
    ["Supersaw · low fifths", 2, d],
    ["Supersaw chords", d, 4],
  ] as const) {
    const layer = landing(name);
    expect(layer.length, name).toBeGreaterThan(0);
    for (const n of layer) {
      expect(n.t).toBe(start);
      expect(n.duration).toBeGreaterThan(from);
      expect(n.duration).toBeLessThan(to);
    }
  }

  const tone = lane(s, "Sky · wide supersaw", "filter.cutoff");
  expect(hertz(tone(start))).toBeGreaterThan(11000);
  expect(tone(start + e)).toBeLessThan(tone(start));
  expect(hertz(tone(start + d))).toBeLessThan(3000);
  const release = laneCurves(s, "Chords · rhythmic duck", "level").find((c) =>
    c.points.some((p) => p.beat === start + 4 && p.value === 0),
  )!;
  expect(release.interpolation).toBe("smooth");
  const support = release.points.find((p) => p.beat > start + 2 && p.beat < start + d)!;
  expect(support.value).toBeGreaterThan(0.3);
  expect(support.value).toBeLessThan(0.65);
  expect(release.points.at(-1)).toMatchObject({ value: 1 });
});

it("holds A and E under the first piano phrase and releases the pad into the cello", () => {
  const s = createDubstepSong().snapshot();
  const pads = score(s, "Mist · break pad");
  expect(pads).toHaveLength(1);
  expect(pads[0]!.bar).toBe(form.breakdown);
  const notes = pads[0]!.notes;
  const sounding = (beat: number) =>
    notes
      .filter((n) => n.start <= beat && n.start + n.duration > beat)
      .map((n) => n.pitch)
      .sort((a, b) => a - b);
  expect(sounding(4)).toEqual([50, 57, 64, 66]);
  expect(sounding(12)).toEqual([49, 57, 64, 71]);
  expect(notes.filter((n) => n.start < 8 && n.start + n.duration > 8).map((n) => n.pitch)).toEqual([57, 64]);
  const cello = events(s, "Cellos · lower line").find((n) => n.t >= form.breakdown * 4)!;
  expect(notes.every((n) => form.breakdown * 4 + n.start + n.duration < cello.t)).toBe(true);
  const pad = s.channels.find((c) => c.name === "Mist · warm pad")!;
  expect(pad.instrument.parameters["amp.attack"]).toBeGreaterThan(0.6);
  expect(pad.instrument.parameters["amp.release"]).toBeGreaterThan(1);
  const bus = s.mixerChannels.find((m) => m.id === pad.mixerChannelId)!;
  const space = s.mixerChannels.find((m) => m.name === "Space · long hall")!;
  expect(bus.sends.some((send) => send.destinationId === space.id && send.ratio > 0)).toBe(true);
});

it("holds the pedal through each harmony of the break and plays the melody legato in the loud dynamics", () => {
  const s = createDubstepSong().snapshot();
  const clips = score(s, "Grand Piano · breakdown").filter((c) => c.bar >= form.breakdown && c.bar < form.buildII);
  expect(clips).toHaveLength(8);
  for (const clip of clips) {
    // The bass rings until the harmony changes or the left hand strikes the key again.
    const bass = clip.notes.filter((n) => n.start === 0).sort((a, b) => a.pitch - b.pitch)[0]!;
    expect(bass.duration).toBeGreaterThan(3.9);
    // The piano loads five recorded dynamics. Velocities from 100 play the two loudest.
    const melody = clip.notes.filter((n) => Math.round(n.velocity * 127) >= 100).sort((a, b) => a.start - b.start);
    expect(melody.length).toBeGreaterThanOrEqual(3);
    const accompaniment = clip.notes.filter((n) => !melody.includes(n));
    for (const n of accompaniment) expect(Math.round(n.velocity * 127)).toBeLessThan(100);
    expect(Math.max(...accompaniment.map((n) => n.pitch))).toBeLessThan(Math.max(...melody.map((n) => n.pitch)));
    for (const [i, n] of melody.entries()) {
      const next = melody[i + 1];
      if (!next) continue;
      const gap = next.start - (n.start + n.duration);
      expect(gap).toBeGreaterThan(0.02);
      expect(gap).toBeLessThan(0.1);
    }
  }
});

it("throws the last chord of a drop into the long hall and clears both returns before each drop", () => {
  const s = createDubstepSong().snapshot();
  const bus = (name: string) => s.mixerChannels.find((m) => m.name === name)!;
  const space = bus("Space · long hall");
  for (const name of ["Chords · rhythmic duck", "Hook · center"]) {
    const send = lane(s, name, `send.${space.id}.ratio`);
    for (const { start } of dropPhrases) expect(send(start * 4 + 8)).toBe(0);
    for (const seam of seams) {
      expect(send(seam * 4 - 2)).toBeGreaterThan(0.4);
      expect(send(seam * 4 + 4)).toBe(0);
    }
  }
  // Each return multiplies its level by the same gap curve. The hall also carries the scored ducking.
  for (const name of [space.name!, "Hall · filtered return"]) {
    const open = lane(s, name, "level");
    for (const start of dropStarts) {
      expect(open(start * 4 - 2)).toBe(1);
      expect(open(start * 4 - 0.5)).toBeLessThan(0.1);
      expect(open(start * 4)).toBe(start === form.dropII ? 0 : 1);
      expect(open(start * 4 + 1)).toBe(1);
    }
  }
  // Keep one quiet tail behind the Decca recording. No extra short hall on the hammers.
  const sendTo = (name: string) => bus(name).sends.find((x) => x.destinationId === space.id)?.ratio ?? 0;
  expect(bus("Piano · close and hall pairs").sends).toEqual([{ destinationId: space.id, ratio: 0.43 }]);
  for (const m of s.mixerChannels)
    if (m.name !== "Piano · close and hall pairs")
      expect(sendTo(m.name!)).toBeLessThan(sendTo("Piano · close and hall pairs"));
  expect(space.inserts[0]).toMatchObject({ pluginId: "oxitone.reverb" });
});

it("lands both drops on kick, crash, sub, bass and impact out of a cleared beat", () => {
  const s = createDubstepSong().snapshot();
  for (const start of dropStarts) {
    const beat = start * 4;
    const starts = (name: string) => events(s, name).filter((n) => n.t >= beat && n.t < beat + 0.1);
    for (const name of ["Kick", "Crash", "Ride and crash layer", "Sub", "Impact · arrivals", "Noise · release"])
      expect(starts(name), name).toHaveLength(1);
    for (const name of ["Space · long hall", "Hall · filtered return"])
      expect(lane(s, name, "level")(beat - 0.1), name).toBeLessThan(0.1);
  }
  // Drop I opens on the hook, Drop II on the growl alone.
  const at = (name: string, bar: number) => events(s, name).filter((n) => n.t === bar * 4).length;
  expect([at("Lead · horizon theme", form.dropI), at("Maw · talking growl", form.dropI)]).toEqual([1, 0]);
  expect([at("Lead · horizon theme", form.dropII), at("Maw · talking growl", form.dropII)]).toEqual([0, 1]);
});
