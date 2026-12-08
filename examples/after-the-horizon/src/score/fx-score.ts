import type { Project } from "@oxitone/core";
import { builds, dropPhrases, dropStarts, form, seams } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, phrase } from "../shared.js";

/** Risers into each drop, an impact on each arrival and a swell before every phrase inside a drop. */
export function writeTransitions(p: Project, mix: Mix) {
  const lift = p.addTrack("Noise · build lift").use(mix.lift);
  const riser = p.addTrack("Riser · rising saws").use(mix.riser);
  const fall = p.addTrack("Noise · release").use(mix.fall);
  const impact = p.addTrack("Impact · arrivals").use(mix.impact);
  const swell = p.addTrack("Swell · into the phrase").use(mix.swell);
  const boom = p.addTrack("Boom · falling sine").use(mix.boom);

  for (const { start } of builds) {
    // Both stop on beat four of the last bar. The drop lands out of silence.
    phrase(lift, start + 8, 8, [note(72, 0, 30.9, 0.8)], "Air · eight-bar rise");
    phrase(riser, start + 8, 8, [note(54, 0, 30.9, 0.7)], "Riser · one octave in eight bars");
    bar(swell, start + 7, [note(72, 2, 1.98, 0.6)], "Swell · into the rise");
  }
  for (const start of dropStarts) {
    bar(impact, start, [note(60, 0, 3.5, 0.95)], "Impact · drop");
    phrase(fall, start, 2, [note(72, 0, 6.5, 0.8)], "Air · release");
  }
  for (const { start, kind } of dropPhrases) {
    if (!dropStarts.includes(start as (typeof dropStarts)[number])) {
      bar(swell, start - 1, [note(72, 2, 1.98, kind === "hook" ? 0.9 : 0.72)], "Swell · into the phrase");
      bar(impact, start, [note(60, 0, 3, start === form.finale ? 0.9 : 0.62)], "Impact · phrase");
    }
  }
  phrase(fall, form.finale, 2, [note(72, 0, 6.5, 0.7)], "Air · release");

  // Where a drop lands, a swell runs into the downbeat, a sine falls an octave onto the new root
  // and noise settles over the first two bars.
  for (const b of seams) {
    bar(swell, b - 1, [note(72, 2, 1.98, 0.8)], "Swell · into the landing");
    phrase(boom, b, 2, [note(harmonyAt(b).bass + 12, 0, 5, 0.8)], "Boom · the floor drops away");
    bar(impact, b, [note(60, 0, 3.5, 0.7)], "Impact · landing");
    phrase(fall, b, 2, [note(72, 0, 6.5, 0.6)], "Air · settles over the seam");
  }
}
