import type { Project, Track } from "@oxitone/core";
import { dropPhrases, form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, phrase } from "../shared.js";
import { dropMelody } from "./themes.js";

/** A two-bar reply to the hook. Start after the kick, accent three-sixteenth
 * groups, leave the backbeat open and turn down through the chord on bar two. */
function orbitReply(sky: readonly number[], pos: number, climax: boolean) {
  const keys = sky.map((pitch) => pitch + 12);
  const run = (start: number, degrees: number[], accent: number) =>
    degrees.map((degree, i) =>
      note(keys[degree]!, start + i / 4, i % 3 === 0 ? 0.19 : 0.13, accent - [0, 0.13, 0.07][i % 3]!),
    );
  const rising = run(0.5, [0, 1, 2, 1, 2, 3], 0.48);
  // The high E of the lead and the last tom fill get the register to themselves.
  if (climax && pos === 2) return rising;
  // At the turn from A5 to G#5, approach A from below after the lead reaches E.
  const degrees = pos % 4 === 0 ? [2, 1, 0, 1] : [3, 2, 1, 0];
  const answer = run(2.5, !climax && pos === 4 ? [1, 0, 1, 2] : degrees, 0.44);
  if (pos === 6) return [...rising, ...answer];
  return [...rising, ...answer, ...run(4.5, [2, 1, 0, 2, 1, 0], 0.46)];
}

/** Bell figures, a sixteenth arpeggio and vowel cuts around the lead. */
export function writeSparkle(p: Project, mix: Mix) {
  const star = p.addTrack("Star · bell answers").use(mix.star);
  const arpTrack = p.addTrack("Orbit · final arpeggio").use(mix.pluck);
  const vox = p.addTrack("Voice · calls and echoes").use(mix.vox);

  for (const section of dropPhrases) {
    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos;
      const { sky } = harmonyAt(b);
      // The bell moves in contrary motion to the high answer. Leave the
      // exposed lead ascent and the sixteenth-note pluck to carry the finale.
      if (!section.full && section.kind !== "undertow" && pos % 2 === 0 && pos > 0) {
        const pitches = section.kind === "answer" ? [sky[3], sky[2], sky[1]] : [sky[1], sky[2], sky[3]];
        bar(
          star,
          b,
          pitches.map((key, i) => note(key! + 12, [0.75, 1.25, 1.5][i]!, i === 2 ? 0.32 : 0.18, [0.52, 0.4, 0.6][i]!)),
          "Star · inside the held note",
        );
      }
      if (b === form.finale) {
        // Continue the two eighths of the E pickup. Double the rate on bar two.
        phrase(
          arpTrack,
          b,
          2,
          [
            note(73, 0.5, 0.28, 0.44),
            note(78, 1, 0.28, 0.38),
            note(81, 1.5, 0.32, 0.43),
            note(78, 2.5, 0.34, 0.4),
            note(73, 3, 0.32, 0.37),
            ...orbitReply(sky, pos, false).filter((n) => n.start >= 4),
          ],
          "Orbit · eighths into sixteenths",
        );
      } else if (section.full && pos % 2 === 0) {
        phrase(arpTrack, b, 2, orbitReply(sky, pos, section.kind === "climax"), "Orbit · sixteenth arpeggio");
      }
    }
  }
  bar(arpTrack, form.finale - 1, [note(71, 3, 0.32, 0.39), note(76, 3.5, 0.34, 0.42)], "Orbit · upbeat into Beyond");
  // Let the build voice sing the calls, tapering before each bass pickup.
  phrase(
    vox,
    form.dropII,
    8,
    dropMelody("undertow")
      .filter((n) => n.start < 28)
      .map((n) => note(n.pitch, n.start, Math.min(n.duration, 1.32), n.start % 4 === 0 ? 0.7 : 0.62)),
    "Voice · sing the calls",
  );
  // After the drums have gone the voice remembers the cell once.
  bar(
    vox,
    form.reprise + 5,
    [note(73, 0, 1.42, 0.5), note(76, 1.5, 1.58, 0.52), note(78, 3, 0.98, 0.5)],
    "Voice · last echo",
  );
}

/** The lower pulse answers the attack of each call. Leave the last two
 * notes to the unison lead that will open the chorus. */
export function writePrism(track: Track) {
  const notes = dropMelody("undertow")
    .filter((n) => n.start < 28)
    .flatMap(({ pitch, start, velocity }) => {
      const key = pitch - 12;
      if (start % 4 === 0) return [note(key, start, 0.62, velocity), note(key, start + 0.75, 0.53, velocity * 0.72)];
      return [note(key, start, start % 4 === 3 ? 0.28 : 0.96, velocity * 0.88)];
    });
  phrase(track, form.dropII, 8, notes, "Prism · octave pulses");
}
