import { form } from "./form.js";

/** The sub root, piano left hand, sustained inner voices and supersaw voicing are scored independently. */
export interface Chord {
  /** Written bass from D1 to D2. Drop II takes the D root down an octave. */
  bass: number;
  left: number;
  inner: readonly [number, number, number];
  /** The wide layer usually keeps E5 on top. B minor follows the melody. */
  sky: readonly [number, number, number, number];
}

const fSharp: Chord = { bass: 30, left: 54, inner: [57, 61, 64], sky: [61, 66, 69, 76] };
// D keeps its inner voices on A–D–F#. The major seventh belongs above, to the lead and violins:
// a C#4 inside the chord would rub a semitone against the D4 of the centre saws and the piano.
const dMajor: Chord = { bass: 38, left: 50, inner: [57, 62, 66], sky: [57, 66, 69, 76] };
const aMajor: Chord = { bass: 33, left: 57, inner: [59, 61, 64], sky: [61, 64, 69, 76] };
const aOverCSharp: Chord = { ...aMajor, bass: 37, left: 49 };
const eMajor: Chord = { bass: 28, left: 52, inner: [59, 64, 68], sky: [59, 64, 68, 76] };
const bMinor: Chord = { bass: 35, left: 59, inner: [57, 62, 66], sky: [62, 66, 69, 74] };
const eSuspended: Chord = { ...eMajor, inner: [59, 64, 69], sky: [59, 64, 69, 76] };
const eAddNine: Chord = { ...eMajor, inner: [59, 64, 66] };

const chorus = [fSharp, dMajor, aMajor, eMajor];
// The rack of Drop II plays D from D1, below the kick.
const deepD: Chord = { ...dMajor, bass: 26 };
const bridge = [dMajor, aOverCSharp, fSharp, eMajor, dMajor, aOverCSharp, bMinor, eSuspended];
/** The last eight bars of the final chorus lift through VI and VII before landing on the tonic. */
const climax = [dMajor, eMajor, fSharp, eMajor];
/** Drop II stays on the tonic for longer, then changes on every bar of its last four. */
const cutupChords = [
  ...[fSharp, fSharp, deepD, deepD, fSharp, fSharp, aMajor, eMajor],
  ...[fSharp, fSharp, deepD, deepD, fSharp, deepD, aMajor, eMajor],
];
const outro = [dMajor, dMajor, aOverCSharp, aOverCSharp, eSuspended, eMajor, fSharp, fSharp];

/** All three statements of the hook share the same two-bar changes. */
export function harmonyAt(bar: number): Chord {
  if (bar >= form.outro) return outro[Math.min(bar - form.outro, outro.length - 1)]!;
  if (bar >= form.dropII && bar < form.finale) return cutupChords[bar - form.dropII]!;
  if (bar === form.buildII + 12 || bar === form.buildII + 13) return bMinor;
  if (bar === 6 || bar === form.dropI - 2 || bar === form.dropII - 2 || bar === form.outro - 2) return eSuspended;
  if (bar === form.breakdown - 1 || bar === form.reprise - 1) return eAddNine;
  if (bar === form.buildII - 1) return eMajor;
  if (bar >= form.breakdown && bar < form.buildII) return bridge[Math.floor((bar - form.breakdown) / 2)]!;
  if (bar >= form.finale + 8 && bar < form.reprise) return climax[Math.floor((bar - form.finale - 8) / 2)]!;
  return chorus[Math.floor(bar / 2) % chorus.length]!;
}

/** Fifth and octave above the bassline, for the centred low saw layer. */
export function powerChord(bar: number): readonly [number, number] {
  const root = harmonyAt(bar).bass;
  const bass = root === deepD.bass ? dMajor.bass : root;
  return [bass + 19, bass + 24];
}

/** D is written on D2 for the chorus bassline. The growl rack always takes the lower one. */
export const rackRoot = (bass: number) => (bass > 37 ? bass - 12 : bass);
