import type { Project } from "@oxitone/core";
import type { DrumArrangement } from "./drum-arrangement.js";
import { builds, form } from "./form.js";
import { harmonyAt, powerChord } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, phrase } from "../shared.js";

// The voice calls the three-note cell one chord tone higher every two bars, then repeats one note.
const calls = [
  [73, 76, 78],
  [76, 78, 81],
  [78, 81, 85],
] as const;

/** Sixteen bars each: eight of groove, then eight in which every layer rises toward the drop. */
export function writeBuilds(p: Project, mix: Mix, drums: DrumArrangement) {
  const saw = p.addTrack("Supersaw · build swell").use(mix.saw);
  const body = p.addTrack("Supersaw · build fifths").use(mix.body);
  const reese = p.addTrack("Undertow · reese").use(mix.reese);
  const vox = p.addTrack("Voice · build calls").use(mix.vox);

  for (const { start, second } of builds) {
    for (let pos = 0; pos < 16; pos++) {
      const b = start + pos,
        h = harmonyAt(b);
      drums.build(b, pos, second);
      // Only the first lift needs a pad under the acoustic answer. The second
      // already has octave piano and eighth-note guitar in the same register.
      if (!second && pos < 6 && pos % 2 === 0) {
        const strength = 0.29 + pos * 0.05;
        phrase(
          saw,
          b,
          2,
          [note(h.sky[1], 0.5, 7.25, strength), note(h.sky[2], 1.5, 6.19, strength * 0.91)],
          "Sky · two voices behind the piano",
        );
      } else if (pos % 2 === 0 && pos >= 6) {
        // Two-bar chords. Only a voice whose note changes is re-struck, so suspensions resolve inside the tie.
        const length = pos === 14 ? 6 : 7.82;
        phrase(
          saw,
          b,
          2,
          h.sky.slice(0, 3).flatMap((pitch, i) => {
            const next = harmonyAt(b + 1).sky[i]!;
            const velocity = 0.66 + pos * 0.014 - i * 0.018;
            return pitch === next
              ? [note(pitch, 0, length, velocity)]
              : [note(pitch, 0, 3.93, velocity), note(next, 4, length - 4, velocity)];
          }),
          "Sky · open the filter",
        );
      }
      if (pos % 2 === 0 && pos >= 10) {
        const length = pos === 14 ? 6 : 7.82;
        phrase(
          body,
          b,
          2,
          powerChord(b).map((k) => note(k, 0, length, 0.6 + pos * 0.012)),
          "Body · build fifths",
        );
      }
      if (pos % 2 === 0 && pos >= (second ? 0 : 4)) {
        phrase(
          reese,
          b,
          2,
          [note(h.bass + 12, 0, pos === 14 ? 5.7 : 7.71, 0.62 + pos * 0.004)],
          "Undertow · build swell",
        );
      }
      if (pos >= 8 && pos < 14 && pos % 2 === 0) {
        // Over Bm7 the last call lands on B, leaving the violin on D.
        const [a, c, e] = second && pos === 12 ? ([78, 81, 83] as const) : calls[(pos - 8) / 2]!;
        bar(vox, b, [note(a, 0, 1.42, 0.7), note(c, 1.5, 1.58, 0.74), note(e, 3, 0.95, 0.8)], "Voice · rising call");
      } else if (pos === 14) {
        bar(
          vox,
          b,
          (second ? [0, 1.5, 3] : [0, 1, 2, 3]).map((t) => note(81, t, 0.7, 0.72 + t * 0.03)),
          second ? "Voice · anticipate the hook" : "Voice · quarter-note chops",
        );
      } else if (pos === 15) {
        bar(
          vox,
          b,
          (second ? [0, 0.5, 1] : [0, 0.5, 1, 1.5]).map((t) => note(80, t, 0.36, 0.8 + t * 0.04)),
          "Voice · eighth-note chops",
        );
      }
    }
  }
  // The reese returns under the last strings of the break.
  for (const b of [form.buildII - 6, form.buildII - 4, form.buildII - 2])
    phrase(
      reese,
      b,
      2,
      [note(harmonyAt(b).bass + 12, 0, 7.72, 0.43 + (b - form.buildII + 6) * 0.035)],
      "Undertow · under the strings",
    );
}
