import { expect, it } from "vitest";
import { bends, gestures } from "../../src/score/gestures.js";
import { chorusCuts } from "../../src/score/chorus-cuts.js";
import { cutup } from "../../src/score/cutup.js";
import { dropPhrases, form } from "../../src/score/form.js";
import { createDubstepSong } from "../../src/song.js";
import { at, events, laneCurves } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const voices = {
  maw: "Maw · talking growl",
  razor: "Razor · scream",
  chainsaw: "Chainsaw · tearing saws",
  piston: "Piston · metal stabs",
  chip: "Chip · pulse arpeggio",
} as const;
type Voice = keyof typeof voices;
const spoken = dropPhrases.flatMap((phrase) =>
  Array.from({ length: 8 }, (_, pos) => {
    const bar = phrase.start + pos;
    if (phrase.kind === "cutup") return cutup[bar - form.dropII]!.cuts.map((c) => ({ ...c, beat: bar * 4 + c.start }));
    if (phrase.kind === "climax" && pos === 7) return [];
    return chorusCuts(pos).map((c) => ({ ...c, beat: bar * 4 + c.start }));
  }).flat(),
);
const macro = (voice: Voice, index: 1 | 2 | 3) => laneCurves(s, `Rack · ${voice}`, `macro${index}`)[0]!;

it("starts every gesture closed or open as written and stays inside the macro range", () => {
  for (const knots of Object.values(gestures)) {
    expect(knots[0]![0]).toBe(0);
    expect(knots.at(-1)![0]).toBe(1);
    for (const [i, [time, vowel, open]] of knots.entries()) {
      if (i) expect(time).toBeGreaterThan(knots[i - 1]![0]);
      for (const value of [vowel, open]) expect(value >= 0 && value <= 1).toBe(true);
    }
  }
  for (const knots of Object.values(bends))
    for (const [, semitones] of knots) expect(Math.abs(semitones)).toBeLessThanOrEqual(12);
});

it("speaks the vowel and the opening of every cut on its own note", () => {
  expect(spoken.length).toBeGreaterThan(100);
  for (const voice of Object.keys(voices) as Voice[]) {
    const own = spoken.filter((c) => c.voice === voice);
    expect(
      events(s, voices[voice]).map((n) => n.t),
      voice,
    ).toEqual(own.map((c) => expect.closeTo(c.beat, 3)));
    const vowel = macro(voice, 1);
    const open = macro(voice, 2);
    expect([vowel.interpolation, open.interpolation]).toEqual(["linear", "linear"]);
    for (const c of own) {
      const knots = gestures[c.gesture];
      for (let pulse = 0; pulse < c.pulses; pulse++) {
        const [time, v, o] = knots[1]!;
        const beat = c.beat + (c.length * (pulse + time * 0.97)) / c.pulses;
        expect(at(vowel.points, beat), `${voice} vowel at ${beat}`).toBeCloseTo(v, 2);
        expect(at(open.points, beat), `${voice} opening at ${beat}`).toBeCloseTo(o, 2);
      }
    }
  }
});

it("bends only the cuts that ask for it and is back in tune at the next onset", () => {
  for (const voice of Object.keys(voices) as Voice[]) {
    const { points } = macro(voice, 3);
    for (const c of spoken.filter((x) => x.voice === voice)) {
      const knots = c.bend ? bends[c.bend] : ([[0, 0]] as const);
      const semitones = (beat: number) => (at(points, beat) - 0.5) * 24;
      expect(semitones(c.beat), `${voice} at ${c.beat}`).toBeCloseTo(knots[0]![1], 3);
      expect(semitones(c.beat + c.length - 0.001)).toBeCloseTo(knots.at(-1)![1], 0);
    }
  }
});

it("moves both formants of the mouth with the vowel, below and above one kilohertz", () => {
  for (const [voice, throat, mouth] of [
    ["maw", [280, 780], [820, 2900]],
    ["razor", [620, 1350], [1500, 3900]],
  ] as const) {
    const name = `Rack · ${voice}`;
    const slot = s.channels.find((c) => c.name === name)!.effectChain.findIndex((fx) => fx.pluginId === "oxitone.eq");
    const vowel = macro(voice, 1).points;
    for (const [band, [closed, open]] of [
      [2, throat],
      [3, mouth],
    ] as const) {
      const { points } = laneCurves(s, name, `insert.${slot}.parameter.band${band}.freqHz`)[0]!;
      expect(points.map((p) => p.beat)).toEqual(vowel.map((p) => p.beat));
      for (const [i, p] of points.entries())
        expect(20 * 1000 ** p.value).toBeCloseTo(closed * (open / closed) ** vowel[i]!.value, 0);
    }
  }
});
