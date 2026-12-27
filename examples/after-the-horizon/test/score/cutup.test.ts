import { expect, it } from "vitest";
import { cutup, sungCuts } from "../../src/score/cutup.js";
import { form } from "../../src/score/form.js";
import { harmonyAt, rackRoot } from "../../src/score/harmony.js";
import { createDubstepSong } from "../../src/song.js";
import { events, score } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const start = form.dropII * 4;
const end = form.finale * 4;
const part = (name: string) => events(s, name).filter((n) => n.t >= start && n.t < end);
const rack = [
  "Maw · talking growl",
  "Razor · scream",
  "Chainsaw · tearing saws",
  "Piston · metal stabs",
  "Chip · pulse arpeggio",
];

it("cuts one bass line across five voices without two of them sounding together", () => {
  expect(cutup).toHaveLength(form.finale - form.dropII);
  const line = rack.flatMap((name) => part(name).map((n) => ({ ...n, name }))).sort((a, b) => a.t - b.t);
  expect(line).toHaveLength(cutup.reduce((sum, { cuts }) => sum + cuts.length, 0));
  for (const [i, n] of line.entries())
    if (i) expect(line[i - 1]!.t + line[i - 1]!.duration, `cut at ${n.t - start}`).toBeLessThanOrEqual(n.t + 1e-6);
  // Every voice has a part and no voice holds the line for a whole bar.
  for (const name of rack) expect(part(name).length, name).toBeGreaterThan(0);
  for (const [bar, { cuts }] of cutup.entries())
    expect(new Set(cuts.map((c) => c.voice)).size, `bar ${bar}`).toBeGreaterThanOrEqual(2);
});

it("changes voice or syllable between neighbouring cuts outside the stutters", () => {
  for (const [bar, { cuts }] of cutup.entries())
    for (const [i, c] of cuts.entries()) {
      const last = cuts[i - 1];
      if (!last || c.length < 0.29 || last.length < 0.29) continue;
      if (last.voice === "chainsaw" && c.voice === "chainsaw") continue;
      expect([last.voice, last.gesture], `bar ${bar} beat ${c.start}`).not.toEqual([c.voice, c.gesture]);
    }
});

it("clears a sixteenth ahead of every backbeat and turns to four on the floor for four bars", () => {
  for (const [bar, { kicks, snares, cuts }] of cutup.entries()) {
    const floor = bar >= 8 && bar < 12;
    expect(snares).toEqual(floor ? [1, 3] : [2]);
    expect(kicks.slice(0, 1)).toEqual([0]);
    if (floor) expect(kicks).toEqual([0, 1, 2, 3]);
    for (const snare of snares)
      for (const c of cuts)
        expect(c.start + c.length <= snare + 1e-9 || c.start >= snare + 0.2, `bar ${bar} cut ${c.start}`).toBe(true);
  }
  expect(part("Kick").map((n) => n.t - start)).toEqual(cutup.flatMap(({ kicks }, i) => kicks.map((k) => i * 4 + k)));
});

it("sings the hook's C#–E–F# on the scream with the lead doubling it an octave higher", () => {
  const sung = part("Razor · scream").filter((n) => n.t < start + 4);
  expect(sung.map((n) => n.pitch % 12)).toEqual([1, 4, 6]);
  const lead = part("Lead · horizon theme").filter((n) => n.t < end - 1);
  expect(lead).toHaveLength(cutup.reduce((sum, bar) => sum + sungCuts(bar).length + bar.tune.length, 0));
  const scream = part("Razor · scream");
  const tune = new Set(cutup.flatMap((bar, i) => bar.tune.map(([, t]) => start + i * 4 + t)));
  for (const n of lead.filter(({ t }) => !tune.has(t)))
    expect(scream.find((r) => Math.abs(r.t - n.t) < 1e-6)!.pitch, `lead at ${n.t}`).toBe(n.pitch - 12);
});

it("chops the hook across the four-on-the-floor bars, always on top of a cut and never on a kick", () => {
  for (const [bar, { cuts, kicks, tune }] of cutup.entries()) {
    expect(tune.length > 0, `bar ${bar}`).toBe(bar >= 8 && bar < 12);
    for (const [, t] of tune) {
      expect(cuts.some((c) => c.start === t)).toBe(true);
      expect(kicks).not.toContain(t);
    }
  }
  const line = part("Lead · horizon theme").filter((n) => n.t >= start + 32 && n.t < start + 48);
  expect(line.map((n) => n.pitch)).toEqual([73, 76, 78, 81, 78, 73, 76, 78, 81, 78]);
  for (const [i, n] of line.entries()) if (i) expect(line[i - 1]!.t + line[i - 1]!.duration).toBeLessThanOrEqual(n.t);
});

it("keeps the sine under every cut and stab and a saw body under the voices without a chest", () => {
  const sub = part("Sub");
  const body = part("Bassline · harmonic weight");
  const covers = (notes: typeof sub, t: number, until: number) =>
    notes.some((n) => n.t <= t + 1e-6 && n.t + n.duration >= until - 1e-6);
  for (const [bar, { cuts, stabs }] of cutup.entries()) {
    const root = rackRoot(harmonyAt(form.dropII + bar).bass);
    const base = start + bar * 4;
    expect(root).toBeLessThanOrEqual(37);
    for (const [t, length] of [...stabs, ...cuts.map((c) => [c.start, c.length] as const)])
      expect(covers(sub, base + t, base + t + length), `sub at bar ${bar} beat ${t}`).toBe(true);
    for (const n of sub.filter((n) => n.t >= base && n.t < base + 4)) expect(n.pitch).toBe(root);
    for (const c of cuts)
      if (c.voice === "razor" || c.voice === "chip")
        expect(covers(body, base + c.start, base + c.start + c.length), `body at ${bar}:${c.start}`).toBe(true);
  }
});

it("fires the chord stack as short edits and leaves the last beat to the upbeat", () => {
  const stabs = part("Supersaw chords");
  expect(new Set(stabs.map((n) => n.t)).size).toBe(cutup.reduce((sum, bar) => sum + bar.stabs.length, 0));
  expect(stabs.every((n) => n.duration < 0.5)).toBe(true);
  for (const name of ["Supersaw · inner triad", "Supersaw · octave shimmer"])
    expect(
      score(s, name)
        .filter((c) => c.bar >= form.dropII && c.bar < form.finale)
        .map((c) => c.bar),
    ).toEqual(cutup.flatMap(({ stabs }, i) => (stabs.length ? [form.dropII + i] : [])));
  for (const name of [...rack, "Sub", "Supersaw chords"])
    expect(
      part(name).every((n) => n.t + n.duration <= end - 1),
      name,
    ).toBe(true);
  const pickup = events(s, "Lead · horizon theme").filter((n) => n.t >= end - 1 && n.t <= end);
  expect(pickup.map((n) => n.pitch)).toEqual([68, 71, 73]);
});
