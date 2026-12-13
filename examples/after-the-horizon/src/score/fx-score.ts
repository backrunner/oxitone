import type { Project } from "@oxitone/core";
import { builds, dropPhrases, dropStarts, form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, phrase } from "../shared.js";

/** Use risers into both drops and leave the two sides of Undertow clear of impacts. */
export function writeTransitions(p: Project, mix: Mix) {
  const glass = p.addTrack("Aurora · reverse chords").use(mix.glass);
  const lift = p.addTrack("Noise · build lift").use(mix.lift);
  const riser = p.addTrack("Riser · rising saws").use(mix.riser);
  const fall = p.addTrack("Noise · release").use(mix.fall);
  const impact = p.addTrack("Impact · arrivals").use(mix.impact);
  const swell = p.addTrack("Swell · into the phrase").use(mix.swell);
  const boom = p.addTrack("Boom · falling sine").use(mix.boom);

  // Anticipate the next harmony. At each build entrance glass brings
  // back C#–E–F# from the opening pulse an octave higher.
  for (const [arrival, keys, strength] of [
    [2, [69], 0.39],
    [4, [69, 76], 0.45],
    [6, [71, 76], 0.42],
    [form.buildI, [73, 76, 78], 0.54],
    [form.buildI + 4, [69, 73, 76], 0.52],
    [form.buildI + 8, [73, 76, 78], 0.56],
    [form.buildII, [73, 76, 78], 0.43],
    [form.buildII + 8, [76, 78, 81], 0.49],
    [form.finale, [73, 76, 78], 0.48],
    [form.reprise, [73, 76, 78], 0.36],
  ] as const) {
    bar(
      glass,
      arrival - 1,
      keys.map((key, i) => note(key, 2 + 0.1 * i, 1.98 - 0.1 * i, strength - 0.04 * i)),
      "Aurora · anticipate the chord",
    );
  }
  for (const [arrival, strength] of [
    [4, 0.32],
    [form.buildI, 0.52],
    [form.buildI + 4, 0.39],
  ] as const) {
    bar(swell, arrival - 1, [note(72, 2, 1.98, strength)], "Swell · lift the pickup");
  }
  phrase(fall, form.buildI, 2, [note(72, 0, 5.8, 0.46)], "Air · open into the beat");

  for (const { start } of builds) {
    // Both stop on beat four of the last bar. The drop lands out of silence.
    phrase(lift, start + 8, 8, [note(72, 0, 30.9, 0.8)], "Air · eight-bar rise");
    phrase(riser, start + 8, 8, [note(54, 0, 30.9, 0.7)], "Riser · one octave in eight bars");
    bar(swell, start + 7, [note(72, 2, 1.98, 0.6)], "Swell · into the rise");
  }
  // Only the first entrance needs a noise transient. Leave the second
  // kick and hook exposed, with a softer wash just behind them.
  bar(impact, form.dropI, [note(60, 0, 3.5, 0.95)], "Impact · drop");
  phrase(fall, form.dropI, 2, [note(72, 0, 6.5, 0.8)], "Air · release");
  phrase(fall, form.dropII, 2, [note(72, 0.14, 5.6, 0.4)], "Air · behind the hook");
  for (const { start, kind } of dropPhrases) {
    if (!dropStarts.includes(start as (typeof dropStarts)[number])) {
      bar(swell, start - 1, [note(72, 2, 1.98, kind === "hook" ? 0.56 : 0.72)], "Swell · into the phrase");
      if (start !== form.finale) bar(impact, start, [note(60, 0, 3, 0.62)], "Impact · phrase");
    }
  }
  phrase(fall, form.finale, 2, [note(72, 0, 6.5, 0.48)], "Air · release");

  // Only the first drop lands with an impact. The second resolves through pitched glass.
  const b = form.breakdown;
  bar(swell, b - 1, [note(72, 2, 1.98, 0.8)], "Swell · into the landing");
  phrase(boom, b, 2, [note(harmonyAt(b).bass + 12, 0, 5, 0.8)], "Boom · the floor drops away");
  bar(impact, b, [note(60, 0, 3.5, 0.7)], "Impact · landing");
  phrase(fall, b, 2, [note(72, 0, 6.5, 0.6)], "Air · settles over the seam");
}
