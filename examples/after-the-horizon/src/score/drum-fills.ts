import { note, type Hit } from "../shared.js";

// Rock-kit keys: rack toms 50 and 48, floor toms 45 and 41, snare 38.
const HIGH = 50,
  MID = 48,
  LOW = 45,
  FLOOR = 41,
  SNARE = 38;

/** Short pickups in the space left by the bass, leaving the last beat of bar 80 to the lead. */
export function undertowFill(pos: number): Hit[] {
  if (pos === 3) return [note(HIGH, 3.5, 0.12, 0.76), note(LOW, 3.75, 0.17, 0.87)];
  if (pos === 7) return [note(MID, 2.5, 0.12, 0.66), note(FLOOR, 2.75, 0.19, 0.84)];
  return [];
}

/** Bar four: a short answer after the backbeat that leaves the downbeat clean. */
export function halfTurn(variant: number): Hit[] {
  if (variant % 2 === 0) return [note(SNARE, 3.25, 0.1, 0.5), note(HIGH, 3.5, 0.16, 0.74), note(LOW, 3.75, 0.18, 0.86)];
  return [
    note(HIGH, 3, 0.14, 0.62),
    note(HIGH, 3.25, 0.14, 0.7),
    note(MID, 3.5, 0.14, 0.78),
    note(FLOOR, 3.75, 0.2, 0.92),
  ];
}

/** Bar eight: sixteenths down the toms from the backbeat to the next downbeat. */
export function fullTurn(variant: number): Hit[] {
  const run =
    variant % 2 === 0 ? [SNARE, SNARE, HIGH, HIGH, MID, LOW, FLOOR] : [HIGH, SNARE, HIGH, MID, MID, LOW, FLOOR];
  const fill = run.map((pitch, i) => note(pitch, 2.25 + i * 0.25, pitch === SNARE ? 0.1 : 0.18, 0.56 + i * 0.058));
  // A flam before the last floor tom.
  return [...fill, note(FLOOR, 3.69, 0.08, 0.5)].sort((a, b) => a.start - b.start);
}
