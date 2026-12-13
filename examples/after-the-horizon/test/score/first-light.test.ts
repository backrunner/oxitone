import { expect, it } from "vitest";
import { createDubstepSong } from "../../src/song.js";
import { dropStarts, form } from "../../src/score/form.js";
import { harmonyAt } from "../../src/score/harmony.js";
import { events, lane, score } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const first = (name: string) => events(s, name).filter((n) => n.t < form.dropI * 4);

it("adds a lower line and picked replies without doubling the pluck or snare", () => {
  const cello = first("Cellos · lower line");
  expect(cello[0]!.t).toBeGreaterThan(8);
  expect(cello.slice(-4).map((n) => n.pitch)).toEqual([54, 52, 50, 54]);
  const last = cello.at(-1)!;
  expect(last.t + last.duration).toBeLessThan(first("Undertow · reese")[0]!.t);
  const pluck = new Set(first("Orbit · signature pulse").map((n) => n.t));
  const guitar = first("Clean Guitar · picked answer");
  expect(guitar.filter((n) => n.t < form.buildI * 4)).toHaveLength(8);
  expect(guitar.filter((n) => n.t >= form.buildI * 4)).toHaveLength(18);
  for (const hit of guitar) {
    expect(harmonyAt(Math.floor(hit.t / 4)).inner).toContain(hit.pitch);
    expect(pluck.has(hit.t)).toBe(false);
    expect(hit.t % 4).not.toBe(2);
  }
});

it("opens the first lift gradually and leaves the octave piano of the second lift exposed", () => {
  const pad = score(s, "Supersaw · build swell");
  const early = pad.filter((c) => c.bar < form.buildI + 6);
  expect(early.map((c) => c.bar)).toEqual([8, 10, 12]);
  for (const [i, clip] of early.entries()) {
    expect(clip.notes.map((n) => n.pitch)).toEqual(harmonyAt(clip.bar).sky.slice(1, 3));
    expect(clip.notes.map((n) => n.start)).toEqual([0.5, 1.5]);
    if (i) expect(clip.notes[0]!.velocity).toBeGreaterThan(early[i - 1]!.notes[0]!.velocity);
  }
  expect(pad.find((c) => c.bar >= form.buildII)!.bar).toBe(form.buildII + 6);
});

it("anticipates the build in glass, brings in filtered air and clears the echo before the drops", () => {
  const glass = score(s, "Aurora · reverse chords");
  for (const start of [form.buildI, form.buildII]) {
    const pickup = glass.find((c) => c.bar === start - 1)!;
    expect(pickup.notes.map((n) => n.pitch)).toEqual([73, 76, 78]);
    for (const n of pickup.notes) expect(n.start + n.duration).toBeCloseTo(3.98);
  }
  expect(first("Swell · into the phrase")[0]!.t).toBe(14);
  expect(first("Noise · release")[0]!.t).toBe(form.buildI * 4);
  const echo = s.mixerChannels.find((m) => m.name === "Hook · dotted echo")!;
  const ratio = `send.${echo.id}.ratio`;
  const pluck = lane(s, "Orbit · pulse and echoes", ratio);
  expect(pluck(3)).toBeGreaterThan(pluck(0));
  expect(pluck(4)).toBeLessThan(pluck(3));
  const fx = lane(s, "Transitions · risers and impacts", ratio);
  expect(fx(form.buildI * 4)).toBeGreaterThan(0);
  expect(fx((form.buildI + 8) * 4)).toBe(0);
  const level = lane(s, echo.name!, "level");
  for (const drop of dropStarts) {
    expect(level(drop * 4 - 0.5)).toBeLessThan(0.1);
    expect(level(drop * 4)).toBe(drop === form.dropII ? 0 : 1);
    expect(level(drop * 4 + 1)).toBe(1);
  }
});
