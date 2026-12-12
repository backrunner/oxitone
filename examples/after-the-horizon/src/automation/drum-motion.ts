import { form } from "../score/form.js";
import type { Mix } from "../mix/mix.js";
import { automation, hz } from "../shared.js";
import { STAGE } from "../mix/gain-staging.js";

/**
 * The kit at one bar: low-pass cutoff in Hz of the kick, snare, toms and hand percussion, low-pass
 * cutoff in Hz of the hats and cymbals, gain of the hats and cymbals, gain of the whole drum group,
 * and the share of the group sent to the hall.
 */
type Distance = readonly [bar: number, shellHz: number, topsHz: number, tops: number, group: number, hall: number];

const open = 20000;

/**
 * A kit sounds far away when it is dull, quiet and reverberant. These five values move together
 * wherever the drums enter gradually or fade, so no hit of a thin groove plays at full brightness.
 * A drop does not fade: its fill runs to the bar line at full brightness and the landing hit rings
 * into the hall. The hats keep a higher cutoff than the drums because a hat below 2 kHz is silence.
 * Bars are zero-based and fractional: 39.5 is beat three of bar 40.
 */
const distance: readonly Distance[] = [
  // First light: the kit opens over the four bars in which it enters and the first four of the lift.
  [0, 300, 4000, 1.4, 0.7, 0.3],
  [form.intro + 4, 300, 4000, 1.4, 0.7, 0.3],
  [form.intro + 6, 560, 4500, 1.35, 0.75, 0.26],
  [form.buildI, 2400, 5500, 1.3, 0.8, 0.14],
  [form.buildI + 2, 8000, 7500, 1.2, 0.82, 0.05],
  [form.buildI + 4, open, 11000, 1.1, 0.84, 0],
  [form.buildI + 8, open, open, 1, 0.87, 0],
  [form.dropI - 0.25, open, open, 1, 0.87, 0],
  [form.dropI, open, open, 1, 1, 0],
  // Weightless: the landing kick and crash are sent to the hall, and then the kit is silent.
  [form.breakdown - 0.02, open, open, 1, 1, 0],
  [form.breakdown, open, open, 1, 1, 0.3],
  [form.breakdown + 2, open, open, 1, 1, 0.3],
  // The distant kick and the hats that lead into the second lift.
  [form.buildII - 5, 500, 4000, 1.4, 0.75, 0.3],
  [form.buildII - 2, 700, 4500, 1.35, 0.78, 0.28],
  [form.buildII, 2400, 5500, 1.3, 0.8, 0.14],
  [form.buildII + 2, open, 9000, 1.15, 0.84, 0],
  [form.buildII + 8, open, open, 1, 0.87, 0],
  [form.dropII - 0.25, open, open, 1, 0.87, 0],
  [form.dropII, open, open, 1, 1, 0],
  // Afterglow: the landing hit, then the kit closes over the eight bars of the reprise.
  [form.reprise - 0.02, open, open, 1, 1, 0],
  [form.reprise, open, open, 1, 1, 0.3],
  [form.reprise + 0.3, 5000, 8000, 1.2, 0.62, 0.3],
  [form.reprise + 4, 1600, 5000, 1, 0.5, 0.36],
  [form.reprise + 7, 420, 3200, 0.7, 0.4, 0.4],
  [form.outro, 240, 3000, 0.5, 0.3, 0.4],
];

/**
 * Write the table onto the drum buses. Faders are normalized so that 0.5 is unity gain, and carry `STAGE` like every bus fader.
 * The cutoff lanes use the logarithmic 20 Hz to 20 kHz scale of the filter.
 */
export function applyDrumDistance(mix: Mix) {
  const { drumBus, topBus, topTone, shells } = mix.percussion;
  const lane = (value: (row: Distance) => number) =>
    automation.polyline(distance.map((row) => ({ beat: row[0] * 4, value: value(row) })));
  for (const { bus, tone } of shells)
    bus.automate(
      tone,
      lane(([, cutoff]) => hz(cutoff)),
    );
  topBus.automate(
    topTone,
    lane(([, , cutoff]) => hz(cutoff)),
  );
  topBus.automate(
    "level",
    lane(([, , , tops]) => (tops * STAGE) / 2),
  );
  drumBus.automate(
    "level",
    lane(([, , , , group]) => (group * STAGE) / 2),
  );
  drumBus.automate(
    `send.${mix.hall.id}.ratio`,
    lane(([, , , , , hall]) => hall),
  );
}
