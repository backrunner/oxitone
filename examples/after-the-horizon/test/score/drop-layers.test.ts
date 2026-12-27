import { expect, it } from "vitest";
import { form } from "../../src/score/form.js";
import { harmonyAt } from "../../src/score/harmony.js";
import { createDubstepSong } from "../../src/song.js";
import { laneCurves, score } from "../helpers/score.js";

it("fills the drop chords with a filtered sixteen-saw inner voicing and releases it before both exits", () => {
  const s = createDubstepSong().snapshot();
  const layer = s.channels.find((c) => c.name === "Sky · drop supersaw")!;
  expect(layer.mixerChannelId).toBe(s.mixerChannels.find((c) => c.name === "Chords · rhythmic duck")!.id);
  const patch = layer.instrument.parameters;
  expect(patch).toMatchObject({ "oscA.wavetable": 1, "oscA.unison": 16, "filter.type": 0 });
  expect(patch["oscA.detune"]).toBeGreaterThan(patch["oscB.detune"]!);
  expect(patch["filterEnv.amount"]).toBeGreaterThan(0);
  expect(patch["filterEnv.sustain"]).toBeLessThan(1);
  expect(laneCurves(s, layer.name!, "macro1")).toEqual(laneCurves(s, "Sky · wide supersaw", "macro1"));

  const sky = score(s, "Supersaw chords").filter((c) => c.bar !== form.breakdown);
  const core = score(s, "Supersaw · inner triad");
  expect(core.map((c) => c.bar)).toEqual(sky.map((c) => c.bar));
  for (const [i, clip] of core.entries()) {
    const strokes = sky[i]!.notes.filter((n) => n.pitch === harmonyAt(clip.bar).sky[0]);
    expect(clip.notes.map((n) => [n.start, n.duration, n.pitch])).toEqual(
      strokes.flatMap((n) => harmonyAt(clip.bar).inner.map((pitch) => [n.start, n.duration, pitch])),
    );
  }
});
