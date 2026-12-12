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

// Keep the sine in E1–D2, even when the growl jumps an octave or a fifth.
function subKey(root: number, offset = 0) {
  if (offset !== 7) return root;
  return root + (root > 31 ? -5 : 7);
}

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
// Leave beat three to the snare. The first two replies return on the offbeat,
// the third breaks into sixteenths, and the fourth stops short of the chorus.
const sentences: readonly (readonly Word[])[] = [
  [
    ["yoi", 0, 0.57, 0, 0],
    ["yoi", 0.75, 0.46, 7, 0.92],
    ["screech", 1.5, 0.3],
    ["wub", 2.5, 0.86, 0, 2],
    ["yoi", 3.5, 0.34, 12, 0.7],
  ],
  [
    ["wub", 0, 1.26, 0, 3],
    ["yoi", 1.5, 0.31, 12, 0.85],
    ["yoi", 2.5, 0.6, 0, 0.08],
    ["screech", 3.25, 0.44],
  ],
  [
    ["yoi", 0, 0.54, 0, 0.15],
    ["wub", 0.75, 0.9, 0, 4],
    ["yoi", 2.25, 0.17, 12, 0.9],
    ["yoi", 2.5, 0.19, 7, 0.5],
    ["yoi", 2.75, 0.48, 0, 0],
    ["wub", 3.5, 0.38, 0, 2],
  ],
  [
    ["wub", 0, 0.84, 0, 2],
    ["wub", 1, 0.78, 7, 4],
    ["screech", 2.5, 0.31],
    ["yoi", 3, 0.39, 0, 0.18],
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
      if (section.kind === "climax" && pos === 7) {
        bar(sub, b, [note(root, 0, 1.94, 0.94)], "Sub · release into the backbeat");
        bar(bass, b, [note(root + 12, 0, 1.27, 0.84), note(root + 19, 1.5, 0.38, 0.71)], "Bassline · final fifth");
        continue;
      }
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
        spoken[voice].push(
          note(root + 12 + offset, start, length, voice === "screech" ? 0.8 : start % 1 === 0 ? 0.94 : 0.84),
        );
        if (voice === "yoi") colors.vowels.push({ beat: b * 4 + start, value: color });
        if (voice === "wub") colors.wobbles.push({ beat: b * 4 + start, perBeat: color });
      }
      for (const voice of ["yoi", "wub", "screech"] as const) bar(tracks[voice], b, spoken[voice], `Growl · ${voice}`);

      const sentence = heavy && words.length > 0;
      const until = words.length ? Math.min(...words.map(([, start]) => start)) - 0.06 : 3.92;
      if (sentence) {
        // Answer the fifths in the sub's own register. Leave the octave jumps to the growl.
        bar(
          sub,
          b,
          words.map(([, start, length, offset]) =>
            note(subKey(root, offset), start, length, start === 0 || start === 2.5 ? 1 : 0.9),
          ),
          "Sub · follows the growl",
        );
        // A short octave on the first hit of each half gives the bass a pitched attack
        // above the sine. Leave the rest of each vowel exposed.
        const accents = [words[0]!, words.find(([, start]) => start > 2)!];
        bar(
          bass,
          b,
          accents.map(([, start, length, offset]) =>
            note(subKey(root, offset) + 12, start, Math.min(length, start === 0 ? 0.5 : 0.27), 0.8),
          ),
          "Bassline · growl accents",
        );
      } else {
        bar(sub, b, [note(root, 0, heavy ? 3.66 : 3.92, 0.94)], "Sub · root");
        const pickupNote = until > 3.5 ? [note(root + (pos % 4 === 0 ? 19 : 12), 3, heavy ? 0.52 : 0.86, 0.66)] : [];
        bar(bass, b, [note(root + 12, 0, Math.min(until, 2.84), 0.84), ...pickupNote], "Bassline · root and pickup");
      }
    }
  }
  return colors;
}
