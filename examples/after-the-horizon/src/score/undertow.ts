/** Every pulse moves the same pair of formants at the chord root. */
export interface Pull {
  start: number;
  length: number;
  pulses: number;
}
type Stroke = readonly [start: number, length: number];
interface UndertowBar {
  kicks: readonly number[];
  strokes: readonly Stroke[];
  bed?: readonly Stroke[];
  subEnd: number;
  pulls: readonly Pull[];
}

const pickup: Pull = { start: 3.5, length: 0.39, pulses: 1 };
export const chorusTurn: Pull = { start: 3.5, length: 0.46, pulses: 2 };

// Give the last eighth of the 3+3+2 call to the bass.
const call: UndertowBar = {
  kicks: [0],
  strokes: [
    [0, 1.29],
    [1.5, 1.28],
    [3, 0.38],
  ],
  bed: [
    [0, 1.85],
    [2.19, 1.71],
  ],
  subEnd: 3.92,
  pulls: [pickup],
};
const push = { ...call, kicks: [0, 1.5] };

// One sustained note on either side of the backbeat. The vowels move
// inside the note while the sine holds through the snare.
const down: Pull = { start: 0, length: 1.62, pulses: 2 };
const up: Pull = { start: 2.25, length: 1.5, pulses: 2 };
const reply: UndertowBar = {
  kicks: [0, 0.75, 3.5],
  strokes: [],
  subEnd: 3.92,
  pulls: [down, up],
};

export const undertow: readonly UndertowBar[] = [
  call,
  reply,
  push,
  // D1. Stretch the first pulse across the kick, then make room for the toms.
  {
    ...reply,
    kicks: [0, 0.75],
    subEnd: 3.41,
    pulls: [
      { ...down, pulses: 1 },
      { ...up, length: 1.08 },
    ],
  },
  call,
  // A1. One extra bounce before the snare, then the original answer.
  { ...reply, pulls: [{ ...down, pulses: 3 }, up] },
  push,
  // E1. Return to the first rhythm. The lead takes the last pulse.
  {
    ...reply,
    kicks: [0, 0.75],
    strokes: [[3, 0.93]],
    pulls: [down, { ...up, length: 0.64, pulses: 1 }],
  },
];
