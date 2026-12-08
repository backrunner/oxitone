import type { Project } from "@oxitone/core";
import { dropPhrases } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, type Hit } from "../shared.js";

type Voice = "yoi" | "wub" | "screech";
/**
 * One bass syllable. `offset` is in semitones above the chord root.
 * `color` selects the vowel for yoi (0…1) and the wobbles per beat for wub.
 */
type Word = readonly [voice: Voice, start: number, length: number, offset?: number, color?: number];

// Melodic phrases: the bass only speaks where the lead rests.
const pickup: readonly Word[] = [["yoi", 3.5, 0.45, 0, 0.3]];
const halfTurn: readonly Word[] = [
  ["yoi", 2.5, 0.45, 0, 0],
  ["yoi", 3, 0.45, 12, 0.6],
  ["wub", 3.5, 0.48, 0, 4],
];
const fullTurn: readonly Word[] = [
  ["screech", 2.5, 0.45],
  ["yoi", 3, 0.45, 0, 0.2],
  ["yoi", 3.5, 0.45, 7, 0.8],
];
// Heavy phrase: every second bar is a full sentence, each with a different rhythm.
const sentences: readonly (readonly Word[])[] = [
  [
    ["yoi", 0, 0.7, 0, 0],
    ["yoi", 0.75, 0.7, 0, 0.5],
    ["wub", 1.5, 1.45, 0, 2],
    ["screech", 3, 0.45],
    ["yoi", 3.5, 0.45, 12, 0.9],
  ],
  [
    ["wub", 0, 1.45, 0, 3],
    ["yoi", 1.5, 0.45, 12, 0.4],
    ["yoi", 2.5, 0.45, 0, 0.1],
    ["screech", 3, 0.95],
  ],
  [
    ["yoi", 0, 0.45, 0, 0.2],
    ["yoi", 0.5, 0.45, 0, 0.5],
    ["yoi", 1, 0.45, 0, 0.8],
    ["wub", 1.5, 1.45, 0, 4],
    ["yoi", 3, 0.9, 7, 0.3],
  ],
  [
    ["wub", 0, 1.9, 0, 4],
    ["screech", 2.5, 0.45],
    ["yoi", 3, 0.4, 0, 0.6],
  ],
];

/** Timbre changes the mixer turns into step automation: vowel per yoi note, rate per wub note. */
export interface BassColors {
  vowels: { beat: number; value: number }[];
  wobbles: { beat: number; perBeat: number }[];
}

export function writeDropBass(p: Project, mix: Mix): BassColors {
  const sub = p.addTrack("Sub").use(mix.sub);
  const bass = p.addTrack("Bassline · harmonic weight").use(mix.foundation);
  const tracks = {
    yoi: p.addTrack("Growl · yoi replies").use(mix.yoi),
    wub: p.addTrack("Growl · wub replies").use(mix.wub),
    screech: p.addTrack("Growl · screech accents").use(mix.screech),
  };
  const colors: BassColors = { vowels: [], wobbles: [] };

  for (const section of dropPhrases) {
    const heavy = section.kind === "heavy";
    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos,
        root = harmonyAt(b).bass;
      const words = heavy
        ? pos % 2 === 1
          ? sentences[(pos - 1) / 2]!
          : []
        : pos === 7
          ? fullTurn
          : pos === 3
            ? halfTurn
            : pos % 4 === 1
              ? pickup
              : [];
      const spoken: Record<Voice, Hit[]> = { yoi: [], wub: [], screech: [] };
      for (const [voice, start, length, offset = 0, color = 0] of words) {
        spoken[voice].push(note(root + 12 + offset, start, length, voice === "screech" ? 0.8 : 0.9));
        if (voice === "yoi") colors.vowels.push({ beat: b * 4 + start, value: color });
        if (voice === "wub") colors.wobbles.push({ beat: b * 4 + start, perBeat: color });
      }
      for (const voice of ["yoi", "wub", "screech"] as const) bar(tracks[voice], b, spoken[voice], `Growl · ${voice}`);

      const sentence = heavy && words.length > 0;
      const until = words.length ? Math.min(...words.map(([, start]) => start)) - 0.06 : 3.92;
      if (sentence) {
        // Under a full sentence the sine re-articulates with every syllable.
        bar(
          sub,
          b,
          words.map(([, start, length]) => note(root, start, length, 0.94)),
          "Sub · follows the growl",
        );
      } else {
        bar(sub, b, [note(root, 0, 3.92, 0.94)], "Sub · root");
        const pickupNote = until > 3.5 ? [note(root + (pos % 4 === 0 ? 19 : 12), 3, 0.86, 0.66)] : [];
        bar(bass, b, [note(root + 12, 0, Math.min(until, 2.84), 0.84), ...pickupNote], "Bassline · root and pickup");
      }
    }
  }
  return colors;
}
