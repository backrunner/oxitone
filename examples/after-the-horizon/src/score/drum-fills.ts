import { note, type Hit } from "../shared.js";

// Rock-kit keys: rack toms 50 and 48, floor toms 45 and 41, snare 38.
const HIGH = 50,
  MID = 48,
  LOW = 45,
  FLOOR = 41,
  SNARE = 38;

/** Drop II leaves the turns to the bass. Two floor toms announce each change of groove. */
export function cutupFill(pos: number): Hit[] {
  if (pos === 7 || pos === 11) return [note(MID, 3.5, 0.12, 0.8), note(FLOOR, 3.75, 0.19, 0.95)];
  return [];
}

/** Bar four: two toms under the scream, clear of the downbeat. */
export function halfTurn(variant: number): Hit[] {
  return variant % 2 === 0
    ? [note(HIGH, 3.5, 0.16, 0.74), note(LOW, 3.75, 0.18, 0.86)]
    : [note(MID, 3.5, 0.14, 0.78), note(FLOOR, 3.75, 0.2, 0.92)];
}

/** Bar eight: sixteenths down the toms behind the last three growls. */
export function fullTurn(variant: number): Hit[] {
  const run = variant % 2 === 0 ? [SNARE, HIGH, MID, LOW, FLOOR] : [HIGH, SNARE, MID, LOW, FLOOR];
  return run.map((pitch, i) => note(pitch, 2.75 + i * 0.25, pitch === SNARE ? 0.1 : 0.18, 0.62 + i * 0.075));
}
