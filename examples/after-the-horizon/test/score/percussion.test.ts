import { expect, it } from "vitest";
import { drumkitStateSchema } from "@oxitone/protocol";
import { dropPhrases, form } from "../../src/score/form.js";
import { createDubstepSong } from "../../src/song.js";
import { score } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const bars = (name: string) => new Map(score(s, name).map((clip) => [clip.bar, clip.notes]));
const dropBars = dropPhrases.flatMap((phrase) => Array.from({ length: 8 }, (_, pos) => ({ phrase, pos })));
/** Bars four and eight of a phrase end in a tom fill. */
const turns = (pos: number) => pos === 3 || pos === 7;
const midi = (velocity: number) => Math.max(1, Math.round(velocity * 127));

it("plays the hats from the EDM kit and spreads each drop bar over both closed samples", () => {
  const track = s.tracks.find((t) => t.name === "Hats · pocket")!;
  const channel = s.channels.find((c) => track.channelIds.includes(c.id))!;
  expect(channel.name).toBe("EDM · open and closed hats");
  const closed = drumkitStateSchema
    .parse(channel.instrument.state)
    .regions.filter((r) => r.keyRange[0] <= 42 && 42 <= r.keyRange[1]);
  expect(closed).toHaveLength(2);
  const layer = (velocity: number) =>
    closed.findIndex((r) => r.velocityRange[0] <= midi(velocity) && midi(velocity) <= r.velocityRange[1]);
  const hats = bars("Hats · pocket");
  const patterns = new Set<string>();
  for (const { phrase, pos } of dropBars) {
    const strokes = hats.get(phrase.start + pos)!.filter((n) => n.pitch === 42);
    if (turns(pos)) continue;
    const layers = new Set(strokes.map((n) => layer(n.velocity)));
    expect(layers.size, `bar ${phrase.start + pos}`).toBeGreaterThanOrEqual(2);
    // Onbeats are softer than the offbeats next to them.
    for (const n of strokes.filter((x) => x.start % 1 === 0))
      expect(n.velocity).toBeLessThan(Math.min(...strokes.filter((x) => x.start % 1 !== 0).map((x) => x.velocity)));
    patterns.add(strokes.map((n) => n.velocity.toFixed(3)).join(" "));
  }
  expect(patterns.size).toBeGreaterThanOrEqual(3);
});

it("adds ghost strokes, side stick and hand drums between the kick and the backbeat", () => {
  const kick = bars("Kick"),
    ghost = bars("Snare · ghost strokes"),
    stick = bars("Side stick · between the beats"),
    hands = bars("Bongos and congas · pickups");
  for (const { phrase, pos } of dropBars) {
    const b = phrase.start + pos,
      taken = [...kick.get(b)!.map((n) => n.start), 2];
    const free = (start: number, others: number[]) => others.every((t) => Math.abs(t - start) > 0.1);
    const ghosts = ghost.get(b) ?? [];
    if (turns(pos)) expect(ghosts).toEqual([]);
    else expect(ghosts.length).toBeGreaterThanOrEqual(1);
    for (const n of ghosts) {
      // Below velocity 64 the EDM kit plays its short snare.
      expect(midi(n.velocity)).toBeLessThanOrEqual(63);
      expect(free(n.start, taken), `ghost ${b}:${n.start}`).toBe(true);
    }
    const clicks = stick.get(b) ?? [];
    expect(clicks.length).toBeGreaterThanOrEqual(1);
    for (const n of clicks) {
      expect(n.pitch).toBe(37);
      expect(free(n.start, [...taken, ...ghosts.map((g) => g.start)]), `stick ${b}:${n.start}`).toBe(true);
    }
    const pickup = hands.get(b) ?? [];
    expect(pickup.length > 0).toBe(phrase.kind !== "undertow" && pos % 4 === 1);
    for (const n of pickup) expect(n.start).toBeGreaterThan(2.4);
  }
  const lift = [form.buildI, form.buildII].flatMap((start) => [4, 5, 6, 7].map((pos) => start + pos));
  for (const b of lift) expect(stick.get(b)!.length).toBeGreaterThanOrEqual(1);
  expect([...stick.keys()].filter((b) => b < form.dropI).sort((a, c) => a - c)).toEqual(lift.slice(0, 4));
});

it("keeps the tambourine for the answer phrase and the final chorus and alternates two maraca strokes", () => {
  const tambourine = bars("Tambourine · two and four");
  const phrases = dropPhrases.filter((phrase) => phrase.full || phrase.kind === "answer");
  expect([...tambourine.keys()].sort((a, b) => a - b)).toEqual(
    phrases.flatMap((phrase) => Array.from({ length: 8 }, (_, pos) => phrase.start + pos)),
  );
  for (const [b, notes] of tambourine) {
    const accents = notes.filter((n) => n.velocity >= 0.6).map((n) => Math.round(n.start));
    expect([1, 3], `bar ${b}`).toEqual(expect.arrayContaining(accents));
    expect(accents[0]).toBe(1);
  }
  for (const notes of bars("Shaker · sixteenths").values())
    for (const n of notes) expect(n.pitch).toBe(Math.round(n.start * 4) % 2 === 0 ? 70 : 69);
  const bus = s.mixerChannels.find((m) => m.name === "Percussion · hands and sticks")!;
  for (const name of ["EDM · rim click", "Hands · tambourine", "Hands · bongos and congas"])
    expect(s.channels.find((c) => c.name === name)!.mixerChannelId).toBe(bus.id);
});
