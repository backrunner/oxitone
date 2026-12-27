import type { Project } from "@oxitone/core";
import { dropPhrases, form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, phrase } from "../shared.js";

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

/** The sixteenth arpeggio of the final chorus and the last call of the voice. */
export function writeSparkle(p: Project, mix: Mix) {
  const arp = p.addTrack("Orbit · final arpeggio").use(mix.pluck);
  const vox = p.addTrack("Voice · calls and echoes").use(mix.vox);
  for (const { start, full, kind } of dropPhrases) {
    if (!full) continue;
    for (let pos = 0; pos < 8; pos += 2) {
      const { sky } = harmonyAt(start + pos);
      phrase(arp, start + pos, 2, orbitReply(sky, pos, kind === "climax"), "Orbit · sixteenth arpeggio");
    }
  }
  // After the drums have gone the voice remembers the cell once.
  bar(
    vox,
    form.reprise + 5,
    [note(73, 0, 1.42, 0.5), note(76, 1.5, 1.58, 0.52), note(78, 3, 0.98, 0.5)],
    "Voice · last echo",
  );
}
