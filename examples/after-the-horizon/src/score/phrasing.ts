import { form, type DropPhrase } from "./form.js";
import { note, type Hit } from "../shared.js";
import { cutup } from "./cutup.js";

type Stroke = readonly [start: number, length: number];

/** Where the bar sits in its eight-bar phrase decides its kick figure, chord rhythm and fill. */
export interface DropBar {
  kicks: readonly number[];
  /** Beat three in half time, beats two and four where Drop II switches to a four-on-the-floor kick. */
  snares: readonly number[];
  /** Chord strokes for the supersaw stack. */
  strokes: readonly Stroke[];
  /** The final chorus stops on its backbeat instead of running a fill. */
  turn: "none" | "half" | "full" | "stop";
}

const kickCycle = [[0], [0, 1.5], [0, 3.5], [0, 1.5], [0], [0, 1.5], [0, 2.75, 3.5], [0]] as const;

export function dropBar(phrase: DropPhrase, pos: number): DropBar {
  if (phrase.kind === "climax" && pos === 7) {
    return {
      kicks: [0],
      snares: [2],
      strokes: [
        [0, 1.28],
        [1.5, 0.43],
      ],
      turn: "stop",
    };
  }
  const turn = pos === 7 ? "full" : pos === 3 ? "half" : "none";
  if (phrase.kind === "cutup") {
    const { kicks, snares, stabs } = cutup[phrase.start + pos - form.dropII]!;
    return { kicks, snares, strokes: stabs, turn: "none" };
  }
  const kicks = kickCycle[pos]!;
  let strokes: readonly Stroke[];
  if (pos === 7) {
    // Two stabs, then the fill.
    strokes = [
      [0, 1.4],
      [1.5, 0.95],
    ];
  } else if (pos % 2 === 1) {
    // Let the backbeat cut the chord off. The rack answers on the next eighth.
    strokes = [
      [0, 1.26],
      [1.5, 0.43],
    ];
  } else {
    // Longer chords under the high lines, one push into the next bar under the first hook.
    strokes =
      phrase.full || phrase.kind === "answer"
        ? [[0, 3.9]]
        : [
            [0, 2.9],
            [3, 0.92],
          ];
  }
  return { kicks, snares: [2], strokes, turn };
}

/** Closed hats on the eighths with accented offbeats. The choruses add an open hat on the upbeat. */
export function dropHats(phrase: DropPhrase, pos: number, bar: DropBar): Hit[] {
  if (phrase.kind === "cutup") return cutupHats(pos, bar);
  const limit = bar.turn === "stop" ? 1.9 : bar.turn === "full" ? 2.4 : bar.turn === "half" ? 2.4 : 4;
  return [0.5, 1, 1.5, 2.5, 3, 3.5]
    .filter((t) => t < limit)
    .map((t) => {
      const open = t === 3.5 && pos % 2 === 0;
      return note(open ? 46 : 42, t, open ? 0.3 : 0.08, open ? 0.6 : t % 1 ? 0.62 : 0.34);
    });
}

/** The bass carries the sixteenths. Hats mark the offbeats of the four-on-the-floor bars and little else. */
function cutupHats(pos: number, { snares }: DropBar): Hit[] {
  if (snares.length > 1) return [0.5, 1.5, 2.5, 3.5].map((t) => note(46, t, 0.2, 0.66));
  const hits = [note(42, 0.5, 0.08, 0.5), note(42, 1, 0.08, 0.62)];
  if (pos % 2 === 0) hits.push(note(42, 3, 0.08, 0.6));
  return hits;
}
