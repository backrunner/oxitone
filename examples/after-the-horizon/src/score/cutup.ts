import { arp, cut, stutter, type Cut } from "./cuts.js";

export interface CutBar {
  kicks: readonly number[];
  snares: readonly number[];
  /** Chord stabs of the supersaw stack. They fill a hole of the bass line or land on top of a metal hit. */
  stabs: readonly (readonly [start: number, length: number])[];
  cuts: readonly Cut[];
  /** Notes of the lead on top of the growls, where the scream does not sing. */
  tune: readonly (readonly [pitch: number, start: number, length: number])[];
}

const half = (kicks: readonly number[], cuts: readonly Cut[], stabs: CutBar["stabs"] = []): CutBar => ({
  kicks,
  snares: [2],
  stabs,
  cuts,
  tune: [],
});
const floor = (cuts: readonly Cut[], stabs: CutBar["stabs"], tune: CutBar["tune"]): CutBar => ({
  kicks: [0, 1, 2, 3],
  snares: [1, 3],
  stabs,
  cuts,
  tune,
});

/**
 * Drop II, sixteen bars. The bass says the hook's 3+3+2 at double speed: cuts on 0, ¾ and 1½, then the
 * snare. The scream sings the hook itself, C#–E–F#, in the second half of the bar. No two neighbouring
 * cuts share both voice and syllable, and the backbeat always has a clear sixteenth in front of it.
 */
export const cutup: readonly CutBar[] = [
  // F#m. Statement.
  half(
    [0, 0.75, 1.5],
    [
      cut("maw", 0, 0.7, "yoi"),
      cut("maw", 0.75, 0.7, "yah"),
      cut("piston", 1.5, 0.3, "oww"),
      cut("razor", 2.5, 0.46, "yah", { key: 7 }),
      cut("razor", 3, 0.46, "aaa", { key: 10 }),
      cut("razor", 3.5, 0.46, "eee", { key: 12, bend: "scoop" }),
    ],
    [[1.5, 0.4]],
  ),
  half(
    [0, 1.25],
    [
      cut("chainsaw", 0, 0.95, "wow", { pulses: 2 }),
      cut("piston", 1, 0.2, "yah"),
      cut("piston", 1.25, 0.2, "oww"),
      cut("piston", 1.5, 0.28, "eee", { key: 12 }),
      cut("maw", 2.5, 1.46, "wow", { pulses: 3 }),
    ],
    [[2.25, 0.2]],
  ),
  // D. The stab answers inside the figure, then the first arpeggio.
  half(
    [0, 1.25],
    [
      cut("maw", 0, 0.7, "yoi"),
      cut("maw", 1.25, 0.5, "oww"),
      ...arp(2.25, 0.125, [12, 16, 19, 23, 24, 23, 19, 16]),
      cut("razor", 3.25, 0.7, "yah", { key: 12, bend: "dive" }),
    ],
    [[0.75, 0.42]],
  ),
  half(
    [0, 0.75],
    [
      cut("chainsaw", 0, 0.7, "yah"),
      ...stutter("piston", 0.75, 4, 0.25, "oww"),
      cut("maw", 2.5, 0.95, "yoi", { pulses: 2 }),
      ...stutter("maw", 3.5, 4, 0.125, "yah", 2),
    ],
    [[2.25, 0.2]],
  ),
  // F#m. Statement again; the scream answers with A–G#–F#.
  half(
    [0, 0.75, 1.5],
    [
      cut("maw", 0, 0.7, "wow"),
      cut("chainsaw", 0.75, 0.7, "yah"),
      cut("piston", 1.5, 0.3, "eee"),
      cut("razor", 2.5, 0.46, "eee", { key: 15 }),
      cut("razor", 3, 0.46, "yah", { key: 14 }),
      cut("razor", 3.5, 0.46, "oww", { key: 12, bend: "fall" }),
    ],
    [
      [0.75, 0.3],
      [1.5, 0.4],
    ],
  ),
  half(
    [0, 1.5],
    [
      cut("maw", 0.5, 0.22, "yah"),
      ...arp(0.75, 0.125, [12, 15, 19, 22, 24, 27]),
      cut("piston", 1.5, 0.28, "oww"),
      cut("maw", 2.5, 0.7, "yoi"),
      cut("maw", 3.25, 0.7, "eee", { bend: "dive" }),
    ],
    [
      [0, 0.4],
      [2.25, 0.2],
    ],
  ),
  // A, then E: the wall rises and the last bar breaks into triplets.
  half(
    [0, 0.75],
    [
      cut("chainsaw", 0, 1.45, "yoi", { bend: "rise" }),
      cut("piston", 1.5, 0.28, "yah", { key: 12 }),
      cut("razor", 2.5, 0.95, "wow", { key: 12, pulses: 2 }),
      cut("maw", 3.5, 0.46, "yoi"),
    ],
    [
      [1.5, 0.4],
      [2.25, 0.2],
    ],
  ),
  half(
    [0, 0.75, 1.5],
    [
      cut("maw", 0, 0.7, "yoi"),
      cut("maw", 0.75, 0.7, "oww"),
      cut("piston", 1.5, 0.3, "eee", { bend: "zap", key: 12 }),
      ...stutter("chainsaw", 2.5, 3, 1 / 3, "yah"),
      cut("maw", 3.5, 0.44, "aaa", { bend: "dive" }),
    ],
    [
      [1.5, 0.4],
      [3, 0.4],
    ],
  ),
  // Complextro. Kick on every beat, a new sound on nearly every eighth and the hook chopped onto the offbeats.
  floor(
    [
      cut("maw", 0.25, 0.22, "yah"),
      cut("maw", 0.5, 0.45, "yoi"),
      cut("razor", 1.25, 0.22, "eee", { key: 12 }),
      cut("piston", 1.75, 0.2, "oww"),
      ...arp(2.25, 0.125, [12, 19, 24, 27, 24, 19]),
      cut("maw", 3.25, 0.22, "yah"),
      cut("chainsaw", 3.5, 0.45, "yoi"),
    ],
    [
      [1, 0.2],
      [1.5, 0.2],
    ],
    [
      [73, 0.5, 0.45],
      [76, 3.5, 0.45],
    ],
  ),
  floor(
    [
      cut("piston", 0.25, 0.2, "eee", { key: 12 }),
      cut("chainsaw", 0.5, 0.45, "wow"),
      cut("maw", 1.25, 0.22, "oww"),
      cut("maw", 1.5, 0.45, "yoi"),
      cut("razor", 2.25, 0.22, "yah", { key: 7 }),
      cut("razor", 2.5, 0.45, "eee", { key: 12, bend: "scoop" }),
      ...arp(3.25, 0.125, [24, 22, 19, 15, 12, 7]),
    ],
    [
      [0, 0.2],
      [3, 0.2],
    ],
    [
      [78, 0.5, 0.45],
      [81, 1.5, 0.45],
    ],
  ),
  floor(
    [
      cut("maw", 0.5, 0.45, "yah"),
      ...arp(1.25, 0.125, [12, 16, 19, 23, 24, 28]),
      cut("piston", 2.25, 0.2, "oww"),
      cut("maw", 2.5, 0.45, "wow"),
      cut("razor", 3.25, 0.22, "aaa", { key: 12 }),
      cut("razor", 3.5, 0.45, "yah", { key: 16, bend: "fall" }),
    ],
    [
      [0.25, 0.2],
      [2, 0.2],
    ],
    [
      [73, 0.5, 0.45],
      [76, 2.5, 0.45],
    ],
  ),
  floor(
    [
      cut("chainsaw", 0.25, 0.7, "yoi"),
      ...stutter("piston", 1.25, 3, 0.25, "oww", 2),
      cut("maw", 2.25, 0.22, "yah"),
      cut("maw", 2.5, 0.45, "yoi"),
      ...stutter("razor", 3.25, 6, 0.125, "eee", 2, 2),
    ],
    [
      [0, 0.2],
      [1, 0.2],
      [2, 0.2],
    ],
    [
      [81, 0.25, 0.7],
      [78, 2.5, 0.45],
    ],
  ),
  // Half time again, heaviest of all: longer cuts and the lowest growls.
  half(
    [0, 1.5],
    [
      cut("chainsaw", 0, 1.45, "wow", { pulses: 3 }),
      cut("maw", 1.5, 0.3, "yah"),
      cut("maw", 2.5, 0.95, "yoi", { pulses: 2 }),
      cut("razor", 3.5, 0.46, "eee", { key: 12, bend: "scoop" }),
    ],
    [[1.5, 0.4]],
  ),
  half(
    [0, 0.75],
    [
      cut("maw", 0, 0.7, "yoi"),
      cut("piston", 0.75, 0.22, "eee"),
      cut("piston", 1, 0.22, "oww"),
      cut("maw", 1.25, 0.55, "oww", { bend: "fall" }),
      cut("chainsaw", 2.5, 0.95, "yah", { pulses: 3 }),
      ...stutter("razor", 3.5, 4, 0.125, "yah", 0, 12),
    ],
    [[2.25, 0.2]],
  ),
  half(
    [0, 0.75, 1.5],
    [
      cut("maw", 0, 0.7, "wow"),
      cut("chainsaw", 0.75, 0.7, "yoi"),
      cut("piston", 1.5, 0.3, "eee", { key: 12 }),
      cut("razor", 2.5, 0.46, "yah", { key: 12 }),
      cut("maw", 3, 0.95, "yoi", { pulses: 2 }),
    ],
    [
      [1.5, 0.4],
      [2.25, 0.2],
    ],
  ),
  // E. One long dive, then nothing but the two notes of the upbeat.
  half(
    [0, 0.75],
    [cut("maw", 0, 0.7, "yoi"), cut("chainsaw", 0.75, 1, "yah"), cut("maw", 2.5, 0.46, "aaa", { bend: "dive" })],
    [[1.75, 0.2]],
  ),
];

/**
 * The hook inside the cut-up. Wherever the scream holds a note for most of an eighth, the lead doubles it
 * an octave higher, so the tune of the song stays in the foreground of its hardest section.
 */
export const sungCuts = ({ cuts }: CutBar): readonly Cut[] =>
  cuts.filter(({ voice, length, bend }) => voice === "razor" && length >= 0.4 && bend !== "dive");
