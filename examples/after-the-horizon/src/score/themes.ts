import type { DropPhrase } from "./form.js";
import { note, type Hit } from "../shared.js";

/** One melody note: pitch, beat within the eight-bar phrase, length. `slide` overlaps the next note. */
type Tone = readonly [pitch: number, beat: number, length: number, slide?: "slide"];

// The lead is monophonic with glide. A note that overlaps its successor slides into it,
// a note that ends early is re-articulated.
const hook: readonly Tone[] = [
  // F#m: the C#–E–F# cell, answered from A
  [73, 0, 1.42],
  [76, 1.5, 1.58, "slide"],
  [78, 3, 2.4],
  [81, 5.5, 1.58, "slide"],
  [80, 7, 1.06, "slide"],
  // D
  [78, 8, 2.9],
  [76, 11, 0.9],
  [73, 12, 1.42],
  [76, 13.5, 1.58, "slide"],
  [78, 15, 0.92],
  // A
  [81, 16, 2.42],
  [80, 18.5, 0.58, "slide"],
  [76, 19, 0.92],
  [73, 20, 1.42],
  [76, 21.5, 1.42],
  [81, 23, 1.08, "slide"],
  // E
  [80, 24, 2.9],
  [83, 27, 0.95],
  [80, 28, 1.42],
  [76, 29.5, 0.92],
  [78, 30.5, 0.58, "slide"],
  [80, 31, 0.9],
];

// Drop I answers by climbing to C#6 over A, then falls to E5 and leaves the last beat to the piano.
const answer: readonly Tone[] = [
  [73, 0, 1.42],
  [76, 1.5, 1.58, "slide"],
  [78, 3, 0.92],
  [81, 4, 1.42],
  [83, 5.5, 1.58, "slide"],
  [85, 7, 1.06, "slide"],
  [81, 8, 2.42],
  [78, 10.5, 0.58, "slide"],
  [76, 11, 0.9],
  [78, 12, 1.42],
  [81, 13.5, 1.42],
  [83, 15, 1.08, "slide"],
  [85, 16, 2.9],
  [83, 19, 0.92],
  [81, 20, 1.42],
  [76, 21.5, 1.42],
  [81, 23, 0.92],
  [80, 24, 1.42],
  [83, 25.5, 1.58, "slide"],
  [80, 27, 0.92],
  [78, 28, 0.92],
  [76, 29, 1.9],
];

// The final chorus changes harmony to D–E–F#m–E. The line holds C#6 as the major seventh of D
// and touches E6 once, on the way into the tonic.
const climax: readonly Tone[] = [
  [78, 0, 1.42],
  [81, 1.5, 1.58, "slide"],
  [85, 3, 3.4],
  [83, 6.5, 0.58, "slide"],
  [81, 7, 1.06, "slide"],
  [83, 8, 1.42],
  [80, 9.5, 1.58, "slide"],
  [83, 11, 0.92],
  [83, 12, 1.42],
  [85, 13.5, 1.58, "slide"],
  [88, 15, 1.08, "slide"],
  [85, 16, 2.9],
  [81, 19, 0.92],
  [78, 20, 1.42],
  [81, 21.5, 1.58, "slide"],
  [85, 23, 1.08, "slide"],
  [83, 24, 2.9],
  [80, 27, 0.92],
  [76, 28, 1.42],
  [78, 29.5, 1.35],
];

// Drop I's question, a descending answer, then the rising A and the E answer.
// The last eighth of each call is sung by the bass. G#–B recalls the build.
const undertow: readonly Tone[] = [
  [73, 0, 1.42],
  [76, 1.5, 1.58, "slide"],
  [78, 3, 0.38],
  [78, 8, 1.42],
  [76, 9.5, 1.58, "slide"],
  [74, 11, 0.38],
  [73, 16, 1.42],
  [76, 17.5, 1.58, "slide"],
  [81, 19, 0.38],
  [80, 24, 1.42],
  [83, 25.5, 1.58, "slide"],
  [80, 27, 0.38],
  [68, 31, 0.43],
  [71, 31.5, 0.44],
];

const lines = { hook, answer, climax, undertow } as const;

/** Long notes and the top of each phrase are played harder. */
export function dropMelody(kind: DropPhrase["kind"]): Hit[] {
  const line = lines[kind];
  const peak = Math.max(...line.map(([pitch]) => pitch));
  // Leave room for the octave pulses beneath the B5 accent.
  const accent = kind === "undertow" ? 0.88 : 0.94;
  return line.map(([pitch, beat, length]) =>
    note(pitch, beat, length, pitch === peak ? accent : length > 2 ? 0.9 : beat % 4 === 0 ? 0.85 : 0.79),
  );
}

/** Release the second pickup early so its tail can clear before the bass. */
export const dropPickup = (second: boolean): Hit[] =>
  second ? [note(68, 2, 0.43, 0.66), note(71, 2.5, 0.31, 0.68)] : [note(68, 2, 0.45, 0.62), note(71, 2.5, 0.55, 0.7)];
