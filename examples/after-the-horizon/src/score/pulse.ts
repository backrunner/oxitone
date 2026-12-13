import type { Track } from "@oxitone/core";
import { builds, form } from "./form.js";
import { bar, note } from "../shared.js";

const cell = [
  [61, 64, 66],
  [62, 64, 66],
  [61, 64, 69],
  [59, 64, 69],
] as const;
const grouped = [0, 1.5, 3] as const;

function plucks(keys: readonly number[], times: readonly number[], strength: number, octave = 0) {
  return times.map((t, i) =>
    note(
      keys[i % keys.length]! + octave,
      t,
      i === 0 ? 0.68 : i === 1 ? 0.43 : 0.7,
      strength * (i === 0 ? 1 : i === 1 ? 0.79 : 0.9),
    ),
  );
}

const liftCell = [cell[0], [57, 64, 66], cell[2], [59, 64, 68]] as const;

function buildKeys(bar: number, position: number): readonly number[] {
  if (bar === form.buildII + 12 || bar === form.buildII + 13) return [62, 66, 69];
  if (position === 14) return cell[3];
  return liftCell[Math.floor(position / 2) % 4]!;
}

export function writePulse(track: Track) {
  for (const [i, keys] of cell.entries()) {
    bar(track, 2 * i, plucks(keys, grouped, 0.76 + i * 0.015), "Orbit · opening cell");
    bar(track, 2 * i + 1, [note(keys[0], 3.5, 0.38, 0.45 + i * 0.02)], "Orbit · pickup after piano");
  }
  for (const { start, second } of builds) {
    for (let pos = 0; pos < 16; pos++) {
      // Let the bridge guitar cross the marker first. Orbit then answers its four offbeats.
      if (second && pos < 2) continue;
      const b = start + pos,
        keys = buildKeys(b, pos),
        upper = pos >= 8 ? 12 : 0;
      if (pos === 15) {
        bar(
          track,
          b,
          [
            note(keys[0]! + upper, 0, 0.4, 0.67),
            ...(second
              ? [note(keys[2]! + upper, 1.5, 0.26, 0.52)]
              : [note(keys[1]! + upper, 1.5, 0.27, 0.6), note(keys[2]! + upper, 2.5, 0.24, 0.54)]),
          ],
          "Orbit · yield to the lead",
        );
      } else if (pos >= 8 && pos % 2 === 1) {
        bar(
          track,
          b,
          [
            note(keys[2]! + upper, 0, 0.45, 0.69),
            note(keys[1]! + upper, 1, 0.23, 0.49),
            note(keys[0]! + upper, 1.5, 0.43, 0.62),
            note(keys[1]! + upper, 2.5, 0.26, 0.47),
            note(keys[2]! + upper, 3, 0.63, 0.65),
          ],
          "Orbit · build variation",
        );
      } else {
        const times = pos < 8 && pos % 2 === 1 ? [0, 2] : grouped;
        bar(track, b, plucks(keys, times, 0.66 + 0.007 * pos, upper), "Orbit · build cell");
      }
    }
  }
  // At the return the piano asks first. Enter after the held piano note and shorten the answer each turn.
  for (const [i, keys] of cell.slice(0, 3).entries()) {
    const notes =
      i < 2 ? [note(keys[1], 1.5, 0.42, 0.56), note(keys[2], 3, 0.68, 0.62)] : [note(keys[1], 3, 0.55, 0.51)];
    bar(track, form.reprise + 1 + 2 * i, notes, "Orbit · answer the reprise");
  }
}
