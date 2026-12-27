import { expect, it } from "vitest";
import { form } from "../../src/score/form.js";
import { createDubstepSong } from "../../src/song.js";
import { events, lane } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const entry = form.reprise * 4;
const outro = form.outro * 4;
const from = (name: string, start: number) => events(s, name).filter((n) => n.t >= start);

it("releases the bass and saws on the backbeat and lets the lead ring into the piano", () => {
  expect(from("Lead · octave layer", entry - 8)).toEqual([]);
  expect(from("Supersaw · octave shimmer", entry - 4)).toEqual([]);
  for (const name of ["Supersaw chords", "Supersaw · low fifths", "Sub", "Bassline · harmonic weight"]) {
    const strokes = from(name, entry - 4);
    expect(strokes.length, name).toBeGreaterThan(0);
    expect(
      strokes.every((n) => n.t + n.duration <= entry - 2),
      name,
    ).toBe(true);
  }
  for (const name of [
    "Maw · talking growl",
    "Razor · scream",
    "Chainsaw · tearing saws",
    "Piston · metal stabs",
    "Chip · pulse arpeggio",
    "Toms · phrase fills",
    "Impact · arrivals",
    "Boom · falling sine",
    "Crash",
    "Ride and crash layer",
  ])
    expect(from(name, entry - 4), name).toEqual([]);
  expect(from("Aurora · reverse chords", entry - 2).map((n) => n.pitch)).toEqual([73, 76, 78]);
  expect(lane(s, "Sky · wide supersaw", "macro1")(entry - 1.6)).toBe(0);
  const echo = s.mixerChannels.find((bus) => bus.name === "Hook · dotted echo")!;
  const send = lane(s, "Hook · center", `send.${echo.id}.ratio`);
  expect(send(entry - 2)).toBeGreaterThan(0.3);
  expect(send(entry - 0.5)).toBeLessThan(0.1);
});

it("hands the opening answer to cello across the outro and lets the guitar have the last two replies", () => {
  const piano = from("Soft Piano · first light", entry).filter((n) => n.pitch >= 66);
  expect(piano.slice(0, 4).map((n) => n.pitch)).toEqual([73, 69, 68, 66]);
  expect(
    piano
      .filter((n) => n.t >= outro - 2)
      .slice(0, 3)
      .map((n) => n.pitch),
  ).toEqual([71, 73, 74]);
  const cello = from("Cellos · lower line", entry);
  expect(cello.map((n) => n.pitch)).toEqual([57, 56, 54, 52, 49]);
  expect(cello[2]!.t).toBeLessThan(outro);
  expect(cello[2]!.t + cello[2]!.duration).toBeGreaterThan(outro + 4);
  expect(from("Clean Guitar · picked answer", entry).map((n) => n.pitch)).toEqual([62, 66, 61]);
  expect(from("Orbit · signature pulse", outro - 8)).toEqual([]);
  expect(from("Kick", entry).map((n) => n.t - entry)).toEqual([0, 4, 8, 12, 16]);
  expect(from("Half-time snare", entry).map((n) => n.t - entry)).toEqual([2, 6]);
  expect(from("Side stick · between the beats", entry).map((n) => Math.floor((n.t - entry) / 4))).toEqual([2, 3]);
  expect(from("Hats · pocket", entry + 16)).toEqual([]);
});
