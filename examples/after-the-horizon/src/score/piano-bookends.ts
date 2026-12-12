import type { Track } from "@oxitone/core";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import { note, phrase } from "../shared.js";

// The pluck asks in the first bar of each pair. The piano answers in the second. The sampler has no
// sustain pedal, so the left hand holds through the phrase while the melody releases between steps.
// Strike together with the pluck on the bar line and leave a little rubato in the answer.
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
        // Let the damper join the steps. Holding A over G# beats against the same sampled strings.
        note(a, 4.025, 1.28, 0.74),
        note(b, 5.53, 0.82, 0.63),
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
        note(a, 4.035, 1.84, 0.66 - i * 0.022),
        note(c, 6, 1.9, 0.58 - i * 0.02),
      ],
      "Lift · leave room for the pulse",
    );
  }

  // The last F# of the lead hangs in the hall. Pick up C# above the tonic,
  // then bring the opening A–G#–F# answer forward into the first bar.
  phrase(
    track,
    form.reprise,
    2,
    [
      note(42, 0, 6.9, 0.61),
      note(73, 0, 1.31, 0.77),
      note(57, 0.065, 3.8, 0.49),
      note(69, 1.5, 0.81, 0.68),
      note(68, 2.5, 0.38, 0.58),
      note(66, 3, 2.21, 0.71),
    ],
    "Afterglow · answer the lead",
  );
  phrase(
    track,
    form.reprise + 2,
    2,
    [note(50, 0, 5.1, 0.55), note(74, 0, 1.38, 0.73), note(69, 1.5, 1.38, 0.63), note(66, 3, 1.96, 0.69)],
    "Afterglow · piano calls, Orbit answers",
  );
  phrase(
    track,
    form.reprise + 4,
    2,
    [note(57, 0, 4.7, 0.51), note(73, 0.03, 1.87, 0.71), note(71, 2.03, 0.82, 0.58), note(69, 3, 2.98, 0.65)],
    "Afterglow · make room for the voice",
  );
  phrase(
    track,
    form.reprise + 6,
    2,
    [
      note(52, 0, 5.2, 0.57),
      note(69, 0, 3.45, 0.67),
      note(68, 4, 1.78, 0.68),
      note(71, 6, 0.81, 0.58),
      note(73, 7.03, 0.69, 0.61),
    ],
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
