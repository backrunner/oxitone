import type { Project } from "@oxitone/core";
import { writeFirstLight } from "./first-light.js";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { createMix } from "../mix/mix.js";
import { writePiano } from "./piano-score.js";
import { bar, note, phrase } from "../shared.js";

export function writeOrchestra(p: Project, mix: ReturnType<typeof createMix>) {
  // One track plays both pairs of microphones of its piano.
  const soft = mix.keys.reduce((track, channel) => track.use(channel), p.addTrack("Soft Piano · first light"));
  const grand = mix.grand.reduce((track, channel) => track.use(channel), p.addTrack("Grand Piano · breakdown"));
  const guitar = p.addTrack("Clean Guitar · picked answer").use(mix.guitar);
  const violin = p.addTrack("Violins · upper line").use(mix.violins);
  const cello = p.addTrack("Cellos · lower line").use(mix.cellos);
  writePiano(soft, grand);
  writeFirstLight(guitar, cello);

  // The guitar picks the chord in eighths from the fourth unit of the second pass, low string on
  // every beat, and carries that motion through the first eight bars of the build.
  for (let b = form.buildII - 4; b < form.buildII + 8; b++) {
    const { inner } = harmonyAt(b);
    const v = 0.46 + 0.14 * Math.min(1, (b - form.buildII + 4) / 4, (form.buildII + 8 - b) / 3);
    bar(
      guitar,
      b,
      Array.from({ length: 8 }, (_, i) =>
        note(inner[[0, 1, 2, 1][i % 4]!]!, i / 2, i % 2 ? 0.42 : 0.58, v * (i % 4 === 0 ? 1 : i % 2 ? 0.74 : 0.86)),
      ),
      "Guitar · picked eighths",
    );
  }

  // The cello enters under the hook quotation and walks A–G#–F#–E–D–E, the answer of the opening
  // dialogue at a quarter of its speed. Every note starts on a downbeat.
  const descent = [57, 56, 54, 52, 50, 52] as const;
  for (const [i, key] of descent.entries())
    phrase(cello, form.breakdown + 4 + 2 * i, 2, [note(key, 0, 7.8, 0.6 + i * 0.012)], "Cello · slow descent");
  phrase(
    cello,
    form.buildII,
    4,
    [note(54, 0, 7.8, 0.66), note(50, 8, 7.8, 0.64)],
    "Cello · through the build entrance",
  );

  // Violins hold A over the first three chords of the second pass, rise to B with the piano and
  // resolve the suspension A–G# in its last two bars.
  phrase(
    violin,
    form.breakdown + 8,
    8,
    [note(69, 0, 15.8, 0.6), note(71, 16, 7.8, 0.64), note(69, 24, 3.9, 0.66), note(68, 28, 3.9, 0.62)],
    "Violins · common tone and suspension",
  );
  for (const [start, keys] of [
    [12, [64, 68, 69, 66]],
    [58, [66, 69, 68, 69, 73, 74]],
  ] as const) {
    for (const [i, k] of keys.entries())
      phrase(violin, start + 2 * i, 2, [note(k, 0.07, 7.62, 0.53 + i * 0.025)], "Violins · lift");
  }
  // Let the cello take E from the last bass reply and walk to F# under the hook.
  bar(cello, form.finale - 1, [note(52, 2.05, 1.8, 0.52)], "Cello · lead into Beyond");
  // Final chorus: one chord tone per harmony, rising from C#5 to A5 under the lead. C#5 is tied
  // across the D chord as its major seventh, in unison with the lead's C#5 there.
  const ascent = [73, 73, 76, 76, 78, 80, 81] as const;
  for (const [i, key] of ascent.entries()) {
    const b = form.finale + 2 * i;
    const next = ascent.slice(i).findIndex((k) => k !== key);
    const tied = next < 0 ? ascent.length - i : next;
    if (ascent[i - 1] !== key)
      phrase(violin, b, 2 * tied, [note(key, 0.06, 8 * tied - 0.3, 0.6 + i * 0.02)], "Violins · rising chord tones");
    phrase(cello, b, 2, [note(harmonyAt(b).left, 0.04, 7.7, 0.62 + i * 0.015)], "Cellos · roots of the last chorus");
  }
  // The line peaks on G#5, then carries the reprise an octave lower while everything else leaves.
  phrase(
    violin,
    form.reprise - 2,
    8,
    [
      note(80, 0.06, 2.3, 0.72),
      note(68, 2.5, 3.97, 0.54),
      note(64, 6.55, 1.32, 0.53),
      note(73, 8, 7.68, 0.57),
      note(66, 16, 7.62, 0.56),
      note(64, 24, 5.32, 0.47),
    ],
    "Violins · carry the reprise",
  );

  // Trade the voice for a low, slower A–G#–F#. Carry the F# across
  // the change to D, then walk down to C# beneath the second piano chord.
  phrase(
    cello,
    form.outro - 2,
    6,
    [
      note(57, 0.12, 3.4, 0.49),
      note(56, 4.05, 3.46, 0.46),
      note(54, 7.85, 5.3, 0.52),
      note(52, 13.5, 1.81, 0.42),
      note(49, 16, 5.82, 0.44),
    ],
    "Cello · carry the answer into Horizon",
  );
  // The clean guitar takes over Orbit's rhythm, losing one note each time.
  bar(guitar, form.outro + 1, [note(62, 1.51, 0.58, 0.41), note(66, 3.04, 0.71, 0.45)], "Guitar · D answer");
  bar(guitar, form.outro + 3, [note(61, 2.98, 0.81, 0.37)], "Guitar · last echo");
}
