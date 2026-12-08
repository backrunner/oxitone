import type { Project } from "@oxitone/core";
import type { DrumArrangement } from "./drum-arrangement.js";
import { dropPhrases, dropStarts, seams } from "./form.js";
import { harmonyAt, powerChord } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { dropBar } from "./phrasing.js";
import { bar, note, phrase } from "../shared.js";
import { dropMelody, dropPickup } from "./themes.js";

/** Lead, its octave layer and the three chord layers for every eight-bar drop phrase. */
export function writeDrops(p: Project, mix: Mix, drums: DrumArrangement) {
  const lead = p.addTrack("Lead · horizon theme").use(mix.lead);
  const flare = p.addTrack("Lead · octave layer").use(mix.flare);
  const saw = p.addTrack("Supersaw chords").use(mix.saw);
  const halo = p.addTrack("Supersaw · octave shimmer").use(mix.halo);
  const body = p.addTrack("Supersaw · low fifths").use(mix.body);

  for (const [i, start] of dropStarts.entries()) bar(lead, start - 1, dropPickup(i === 1), "Horizon · exposed upbeat");
  for (const section of dropPhrases) {
    const melody = dropMelody(section.kind);
    const title = { hook: "drop hook", answer: "rising answer", heavy: "calls", climax: "last ascent" }[section.kind];
    phrase(lead, section.start, 8, melody, `Horizon · ${title}`);
    if (section.full || section.kind === "answer")
      phrase(flare, section.start, 8, melody, `Flare · ${title} an octave above`);

    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos;
      const { sky } = harmonyAt(b);
      const plan = dropBar(section, pos);
      drums.drop(section, pos);
      const bright = section.full || section.kind === "answer";
      // The pedal on top of the voicing is played hardest. Re-struck chords sit a little back.
      const stack = (keys: readonly number[], base: number) =>
        plan.strokes.flatMap(([t, len]) =>
          keys.map((k, i) => note(k, t, len, base + (i === keys.length - 1 ? 0.07 : i * 0.012) - (t > 0 ? 0.05 : 0))),
        );
      bar(saw, b, stack(sky, bright ? 0.83 : 0.78), bright ? "Sky · open chorus" : "Sky · stab and hold");
      bar(halo, b, stack(sky.slice(2), bright ? 0.8 : 0.62), "Halo · upper chord tones");
      bar(body, b, stack(powerChord(b), 0.8), "Body · root and fifth");
    }
  }
  // Each drop lands on the first chord of the section that follows: one stab of the whole stack,
  // which `space-motion.ts` throws into the long hall under the piano's first chord.
  for (const b of seams) {
    const landing = (keys: readonly number[], base: number) => keys.map((k, i) => note(k, 0, 1.9, base - i * 0.012));
    bar(saw, b, landing(harmonyAt(b).sky, 0.86), "Sky · landing chord");
    bar(halo, b, landing(harmonyAt(b).sky.slice(2), 0.72), "Halo · landing chord");
    bar(body, b, landing(powerChord(b), 0.8), "Body · landing chord");
  }
}
