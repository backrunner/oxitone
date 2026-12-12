import type { Track } from "@oxitone/core";
import { bar, note, phrase } from "../shared.js";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";

/** The cello descends from F# through E to D under the first build.
 * Leave the first exchange exposed. Come off the bow before the reese enters. */
export function writeFirstLight(guitar: Track, cello: Track) {
  phrase(
    cello,
    form.intro + 2,
    6,
    [
      note(50, 0.5, 4.85, 0.39), // D3 rises through F# to A
      note(54, 6, 1.82, 0.41),
      note(57, 8, 6.72, 0.47),
      note(52, 16, 3.7, 0.43),
      note(56, 20, 3.4, 0.48),
    ],
    "Cello · into first light",
  );
  phrase(
    cello,
    form.buildI,
    4,
    [note(54, 0, 4.8, 0.54), note(52, 5.5, 1.94, 0.46), note(50, 8, 4.82, 0.52), note(54, 13.5, 1.84, 0.46)],
    "Cello · hand off to the reese",
  );

  // Orbit takes 1, 2-and and 4. Pick the holes in that rhythm, then answer
  // in the opposite direction on the piano bar. Keep beat three open.
  for (let b = form.intro + 4; b < form.buildI + 6; b++) {
    const {
      inner: [low, mid, high],
    } = harmonyAt(b);
    const answer = b % 2 === 1;
    const lift = b >= form.buildI;
    const strength = lift ? 0.51 + 0.012 * (b - form.buildI) : 0.34 + 0.035 * (b - form.intro - 4);
    const hits = answer
      ? [note(high, 1, 0.42, strength), note(mid, 2.5, 0.44, strength * 0.8)]
      : [note(low, 0.5, 0.61, strength), note(high, 2.5, 0.4, strength * 0.91)];
    if (lift) {
      if (answer) hits.push(note(low, 3.5, 0.36, strength * 0.88));
      else hits.splice(1, 0, note(mid, 1, 0.32, strength * 0.67));
    }
    bar(guitar, b, hits, "Guitar · answer between the plucks");
  }
}
