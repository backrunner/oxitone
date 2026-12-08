import { arp, type Project } from "@oxitone/core";
import { dropPhrases, form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, phrase } from "../shared.js";
import { dropMelody } from "./themes.js";

/** Small answers above and around the lead: bell figures, a sixteenth arpeggio and the voice. */
export function writeSparkle(p: Project, mix: Mix) {
  const star = p.addTrack("Star · bell answers").use(mix.star);
  const arpTrack = p.addTrack("Orbit · final arpeggio").use(mix.pluck);
  const vox = p.addTrack("Voice · calls and echoes").use(mix.vox);

  for (const section of dropPhrases) {
    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos;
      const { sky } = harmonyAt(b);
      // The lead holds a long note at the start of every second bar. The bell answers inside it.
      if (section.kind !== "heavy" && pos % 2 === 0 && pos > 0) {
        bar(
          star,
          b,
          [note(sky[2] + 12, 1, 0.4, 0.5), note(sky[3] + 12, 1.5, 0.4, 0.58), note(sky[2] + 24, 2.25, 0.6, 0.52)],
          "Star · inside the held note",
        );
      }
      // `arp` turns the chord into a pattern. The clip repeats it for two bars.
      if (section.full && pos % 2 === 0) {
        const figure = arp(
          sky.map((k) => k + 12),
          "upDown",
          0.25,
          {
            gate: 0.55,
            velocity: 0.5,
            lengthBeats: 4,
            id: `pat_${arpTrack.id}_${b}`,
            name: "Orbit · sixteenth arpeggio",
          },
        );
        const clip = arpTrack.add(figure).at({ bar: b + 1 });
        if (pos < 6 || section.kind !== "climax") clip.loop(2);
      }
    }
    if (section.kind === "heavy")
      phrase(
        vox,
        section.start,
        8,
        dropMelody("heavy").map((n) => ({ ...n, velocity: 0.7 })),
        "Voice · doubles the calls in unison",
      );
  }
  // After the drums have gone the voice remembers the cell once.
  bar(
    vox,
    form.reprise + 5,
    [note(73, 0, 1.42, 0.5), note(76, 1.5, 1.58, 0.52), note(78, 3, 0.98, 0.5)],
    "Voice · last echo",
  );
}
