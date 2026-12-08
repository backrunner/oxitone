import type { Track } from "@oxitone/core";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import { note, phrase } from "../shared.js";

// The pluck asks in the first bar of each pair. The piano answers in the second. The sampler has no
// sustain pedal, so every note is written as long as a held pedal would let it ring. Where the piano
// sounds with the pluck or the pulse it strikes on the bar line: a chord spread over 25 to 60 ms
// against a synth that starts on time is heard as a smear, worst on the first sound of the song.
// Only the answer, which the piano plays alone, keeps a little rubato.
const opening = [
  { guide: 57, answer: [69, 68, 66] },
  { guide: 54, answer: [69, 66, 64] },
  { guide: 61, answer: [76, 73, 71] },
  { guide: 59, answer: [71, 68, 66] },
] as const;

export function writePianoBookends(track: Track) {
  for (const [
    i,
    {
      guide,
      answer: [a, b, c],
    },
  ] of opening.entries()) {
    const start = i * 2,
      bass = harmonyAt(start).bass + 12;
    phrase(
      track,
      start,
      2,
      [
        note(bass, 0, 5.2, 0.58),
        note(guide, 0, 3.55, 0.55),
        note(a, 4.025, 3.6, 0.74),
        note(b, 5.53, 2.2, 0.63),
        note(c, 6.51, 1.4, 0.69),
      ],
      "First light · piano answers Orbit",
    );
  }

  // Bring the answering line into the lift. Leave the second half of the build to strings and pluck.
  for (const [
    i,
    {
      guide,
      answer: [a, , c],
    },
  ] of opening.entries()) {
    const start = 8 + i * 2,
      h = harmonyAt(start);
    phrase(
      track,
      start,
      2,
      [
        note(i < 2 ? h.bass + 12 : h.left, 0, 3.49, 0.54),
        note(guide, 0, 3.35, 0.49),
        note(a, 4.035, 3.6, 0.66 - i * 0.022),
        note(c, 6, 1.9, 0.58 - i * 0.02),
      ],
      "Lift · leave room for the pulse",
    );
  }

  // The reprise starts on the bar line where the last chorus lands, so both hands play on the grid.
  const returnLines = [
    [73, 69, 66],
    [74, 69, 66],
    [73, 71, 69],
  ] as const;
  for (const [i, [a, b, c]] of returnLines.entries()) {
    const start = form.reprise + i * 2;
    phrase(
      track,
      start,
      2,
      [
        note(harmonyAt(start).left, 0, 3.78, 0.53),
        note(a, 0, 3.6, 0.73),
        note(b, 1.5, 2.3, 0.63),
        note(c, 3, 1.96, 0.69),
      ],
      "Afterglow · piano calls, Orbit answers",
    );
  }
  phrase(
    track,
    form.reprise + 6,
    2,
    [note(52, 0, 5.2, 0.57), note(69, 0, 3.45, 0.67), note(68, 4, 1.78, 0.68), note(71, 6.5, 0.98, 0.58)],
    "Afterglow · resolve the suspension",
  );

  phrase(
    track,
    form.outro,
    2,
    [note(50, 0.02, 5.57, 0.57), note(57, 0.09, 3.38, 0.48), note(74, 0.045, 2.87, 0.66), note(69, 4.02, 2.75, 0.62)],
    "Horizon · D major",
  );
  phrase(
    track,
    form.outro + 2,
    2,
    [note(49, 0.02, 5.56, 0.55), note(57, 0.09, 3.48, 0.47), note(73, 0.045, 2.86, 0.64), note(64, 4.02, 2.78, 0.58)],
    "Horizon · A over C sharp",
  );
  phrase(
    track,
    form.outro + 4,
    2,
    [note(52, 0.02, 6.88, 0.55), note(59, 0.08, 4.03, 0.45), note(69, 0.045, 3.65, 0.61), note(68, 4.02, 2.98, 0.59)],
    "Horizon · suspension",
  );
  phrase(
    track,
    form.outro + 6,
    2,
    [note(42, 0, 7.63, 0.57), note(49, 0.055, 7.62, 0.47), note(57, 0.105, 7.59, 0.49), note(66, 0.165, 7.59, 0.65)],
    "F# · home",
  );
}
