import type { DropPhrase } from "./form.js";
import { note, type Hit } from "../shared.js";

type Stroke = readonly [start: number, length: number];

/** Where the bar sits in its eight-bar phrase decides its kick figure, chord rhythm and fill. */
export interface DropBar {
  /** Kick onsets. Beat three always belongs to the snare. */
  kicks: readonly number[];
  /** Chord strokes for the supersaw stack. */
  strokes: readonly Stroke[];
  /** The final chorus stops on its backbeat instead of running a fill. */
  turn: "none" | "half" | "full" | "stop";
}

const kickCycle = [[0], [0, 1.5], [0, 3.5], [0, 1.5], [0], [0, 1.5], [0, 2.75, 3.5], [0]] as const;
const heavyKicks = [[0], [0, 0.75, 3.5], [0, 1.5], [0, 0.75], [0], [0, 0.75, 3.5], [0, 1.5], [0]] as const;

export function dropBar(phrase: DropPhrase, pos: number): DropBar {
  if (phrase.kind === "climax" && pos === 7) {
    return {
      kicks: [0],
      strokes: [
        [0, 1.28],
        [1.5, 0.43],
      ],
      turn: "stop",
    };
  }
  const turn = pos === 7 ? "full" : pos === 3 ? "half" : "none";
  const heavy = phrase.kind === "heavy";
  const kicks = (heavy ? heavyKicks : kickCycle)[pos]!;
  let strokes: readonly Stroke[];
  if (heavy) {
    // Call bars state the 3+3+2 stab rhythm. Reply bars leave the midrange to the growls.
    strokes =
      pos % 2 === 0
        ? [
            [0, 1.3],
            [1.5, 1.3],
            [3, 0.5],
          ]
        : [];
  } else if (pos === 7) {
    // Two stabs, then the fill.
    strokes = [
      [0, 1.4],
      [1.5, 0.95],
    ];
  } else if (turn === "half") {
    // Let the backbeat cut the chord off. The growl answers on the next eighth.
    strokes = [
      [0, 1.26],
      [1.5, 0.43],
    ];
  } else if (phrase.kind === "climax" && pos === 5) {
    // One last syncopated push under the held high C#.
    strokes = [
      [0, 1.32],
      [1.5, 0.91],
      [2.75, 1.12],
    ];
  } else if (phrase.full || phrase.kind === "answer") {
    // Longer chords under the high line; one push into the next bar.
    strokes =
      pos % 2 === 0
        ? [[0, 3.9]]
        : [
            [0, 2.9],
            [3, 0.92],
          ];
  } else {
    strokes =
      pos % 2 === 0
        ? [
            [0, 2.9],
            [3, 0.92],
          ]
        : [
            [0, 1.42],
            [1.5, 1.42],
            [3, 0.92],
          ];
  }
  return { kicks, strokes, turn };
}

/**
 * Closed hats on the eighths with accented offbeats. Later phrases add sixteenth ghosts and a roll.
 * Closed hats switch sample at velocity 64. The quieter one marks the beat.
 */
export function dropHats(phrase: DropPhrase, pos: number, bar: DropBar): Hit[] {
  const busy = phrase.full || phrase.kind !== "hook";
  const limit = bar.turn === "stop" ? 1.9 : bar.turn === "full" ? 2.9 : 4;
  const hits: Hit[] = [];
  for (const [i, t] of [0.5, 1, 1.5, 2.5, 3, 3.5].entries()) {
    const offbeat = t % 1 !== 0;
    const open = t === 3.5 && pos % 2 === 0 && bar.turn === "none";
    // No two bars repeat the same six strokes: each leans on a different offbeat.
    const lean = (i + pos) % 3 === 0 ? 0.05 : 0;
    const velocity = open ? 0.58 : offbeat ? (t === 3.5 ? 0.7 : 0.54 + lean) : 0.3 + lean / 2;
    hits.push(note(open ? 46 : 42, t + (offbeat ? 0.014 : 0), open ? 0.3 : 0.08, velocity));
  }
  if (busy) for (const t of [0.75, 1.75, 2.75, 3.25]) hits.push(note(44, t + 0.008, 0.06, t === 2.75 ? 0.34 : 0.26));
  if (bar.turn === "half") {
    // A thirty-second roll crescendos into the next bar.
    for (let i = 0; i < 8; i++) hits.push(note(42, 3 + i / 8, 0.05, 0.3 + i * 0.055));
  }
  const rolled = bar.turn === "half";
  return hits
    .filter((n) => n.start < limit && !(rolled && n.start >= 2.99 && n.duration > 0.05))
    .sort((a, b) => a.start - b.start);
}
