/** One knot of a gesture: time within the pulse, vowel (table position) and opening (filter, FM). */
type Knot = readonly [time: number, vowel: number, open: number];

/** The syllables of the bass. Each cut names one, so two neighbouring cuts never say the same thing. */
export const gestures = {
  yoi: [
    [0, 0.04, 0.22],
    [0.3, 0.3, 0.86],
    [0.68, 0.9, 1],
    [1, 0.7, 0.62],
  ],
  wow: [
    [0, 0, 0.1],
    [0.42, 0.62, 1],
    [1, 0.04, 0.12],
  ],
  yah: [
    [0, 0.96, 0.7],
    [0.22, 0.52, 1],
    [1, 0.38, 0.8],
  ],
  eee: [
    [0, 0.72, 0.8],
    [0.5, 1, 1],
    [1, 0.88, 0.84],
  ],
  aaa: [
    [0, 0.46, 0.9],
    [1, 0.5, 1],
  ],
  oww: [
    [0, 0.6, 1],
    [0.35, 0.44, 0.9],
    [1, 0, 0.2],
  ],
} as const satisfies Record<string, readonly Knot[]>;
export type Gesture = keyof typeof gestures;

/** Pitch bends in semitones over the length of a cut. */
export const bends = {
  dive: [
    [0, 0],
    [0.3, 0],
    [1, -12],
  ],
  rise: [
    [0, -5],
    [0.8, 0],
    [1, 0],
  ],
  zap: [
    [0, 12],
    [0.3, -4],
    [1, -12],
  ],
  scoop: [
    [0, -3],
    [0.18, 0],
    [1, 0],
  ],
  fall: [
    [0, 0],
    [0.55, 0],
    [1, -5],
  ],
} as const satisfies Record<string, readonly (readonly [time: number, semitones: number])[]>;
export type Bend = keyof typeof bends;
