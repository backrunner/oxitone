import { expect, it } from "vitest";
import { drumkitStateSchema } from "@oxitone/protocol";
import { builds, dropPhrases, form } from "../../src/score/form.js";
import { createDubstepSong } from "../../src/song.js";
import { score } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const bars = (name: string) => new Map(score(s, name).map((clip) => [clip.bar, clip.notes]));
const melodicBars = dropPhrases
  .filter(({ kind }) => kind !== "cutup")
  .flatMap((phrase) => Array.from({ length: 8 }, (_, pos) => ({ phrase, pos })));
/** Bars four and eight of a phrase end in a tom fill. */
const turns = (pos: number) => pos === 3 || pos === 7;
const midi = (velocity: number) => Math.max(1, Math.round(velocity * 127));

it("plays the hats from the EDM kit and spreads each melodic bar over both closed samples", () => {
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
  for (const { phrase, pos } of melodicBars) {
    const strokes = hats.get(phrase.start + pos)!.filter((n) => n.pitch === 42);
    if (turns(pos)) continue;
    const layers = new Set(strokes.map((n) => layer(n.velocity)));
    expect(layers.size, `bar ${phrase.start + pos}`).toBeGreaterThanOrEqual(2);
    // Onbeats are softer than the offbeats next to them.
    for (const n of strokes.filter((x) => x.start % 1 === 0))
      expect(n.velocity).toBeLessThan(Math.min(...strokes.filter((x) => x.start % 1 !== 0).map((x) => x.velocity)));
    patterns.add(strokes.map((n) => n.velocity.toFixed(3)).join(" "));
  }
  expect(patterns.size).toBeGreaterThanOrEqual(2);
});

it("adds the rim click and one ghost stroke to the second half of each lift and to nothing louder", () => {
  const ghost = bars("Snare · ghost strokes"),
    stick = bars("Side stick · between the beats");
  const lift = builds.flatMap(({ start }) => [4, 5, 6, 7].map((pos) => start + pos));
  expect([...stick.keys()].filter((b) => b < form.reprise).sort((a, b) => a - b)).toEqual(lift);
  expect([...ghost.keys()].sort((a, b) => a - b)).toEqual(builds.flatMap(({ start }) => [start + 5, start + 6]));
  // Below velocity 64 the EDM kit plays its short snare.
  for (const n of [...ghost.values()].flat()) expect(midi(n.velocity)).toBeLessThanOrEqual(63);
  for (const n of [...stick.values()].flat()) expect(n.pitch).toBe(37);
  const bus = s.mixerChannels.find((m) => m.name === "Percussion · rim click")!;
  expect(s.channels.find((c) => c.name === "EDM · rim click")!.mixerChannelId).toBe(bus.id);
});

it("opens the hats on every offbeat of the four-on-the-floor bars", () => {
  const hats = bars("Hats · pocket");
  for (let b = form.dropII + 8; b < form.dropII + 12; b++)
    expect(hats.get(b)!.map((n) => [n.pitch, n.start])).toEqual([0.5, 1.5, 2.5, 3.5].map((t) => [46, t]));
});
