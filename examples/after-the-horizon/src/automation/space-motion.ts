import { form, seams } from "../score/form.js";
import type { Mix } from "../mix/mix.js";
import { automation } from "../shared.js";
import { STAGE } from "../mix/gain-staging.js";

/** Keep the first drop's short breath. At the second entrance, hold
 * the earlier chord and delay tails down until the bass has spoken. */
export const clearBeforeDrops = () => {
  const first = form.dropI * 4;
  const second = form.dropII * 4;
  return automation.polyline([
    { beat: 0, value: 1 },
    { beat: first - 1.6, value: 1 },
    { beat: first - 0.9, value: 0.08 },
    { beat: first - 0.05, value: 0.08 },
    { beat: first, value: 1 },
    { beat: second - 1.6, value: 1 },
    { beat: second - 0.9, value: 0 },
    { beat: second + 0.12, value: 0 },
    { beat: second + 0.85, value: 1 },
  ]);
};

/**
 * Reverb throws. The last chord and the last lead note of a drop are sent into the long hall while
 * they fall, so their tail crosses the bar line and decays under the first piano phrase.
 */
export function applySpace(mix: Mix) {
  const throwTo = (wet: number) =>
    automation.polyline([
      { beat: 0, value: 0 },
      ...seams.flatMap((bar) => {
        const beat = bar * 4;
        return [
          { beat: beat - 4, value: 0 },
          { beat: beat - 2.8, value: wet },
          { beat: beat + 2, value: wet },
          { beat: beat + 4, value: 0 },
        ];
      }),
    ]);
  mix.synthBus.automate(`send.${mix.space.id}.ratio`, throwTo(0.6));
  mix.leadBus.automate(`send.${mix.space.id}.ratio`, throwTo(0.5));

  // Echo the ends of the opening pluck phrases. Return to the original
  // send before the high-register voice calls and the accelerating roll.
  const send = (shape: readonly [number, number][]) =>
    automation.polyline(shape.map(([bar, value]) => ({ beat: bar * 4, value })));
  mix.pulseBus.automate(
    `send.${mix.echo.id}.ratio`,
    send([
      [0, 0.33],
      [0.68, 0.33],
      [0.75, 0.57],
      [1, 0.31],
      [2.68, 0.31],
      [2.75, 0.54],
      [3, 0.32],
      [6.68, 0.32],
      [6.75, 0.6],
      [7, 0.37],
      [form.buildI, 0.43],
      [form.buildI + 5.7, 0.39],
      [form.buildI + 8, 0.2],
    ]),
  );
  mix.pulseBus.automate(
    `send.${mix.space.id}.ratio`,
    send([
      [0, 0.27],
      [4, 0.38],
      [form.buildI, 0.46],
      [form.buildI + 4, 0.39],
      [form.buildI + 8, 0.12],
    ]),
  );
  // The pitched swells linger across the early hand-offs. Pull the sends
  // back before the long riser so its top end clears with the roll.
  mix.fxBus.automate(
    `send.${mix.space.id}.ratio`,
    send([
      [0, 0.55],
      [form.buildI, 0.68],
      [form.buildI + 7, 0.48],
      [form.buildI + 9, 0.14],
    ]),
  );
  mix.fxBus.automate(
    `send.${mix.echo.id}.ratio`,
    send([
      [0, 0.26],
      [form.buildI, 0.27],
      [form.buildI + 6, 0.19],
      [form.buildI + 8, 0],
    ]),
  );
  mix.echo.automate("level", automation.scale(clearBeforeDrops(), 0.5 * STAGE));

  // Bus level is normalized 0…1 for a physical gain of 0…2. Every bus fader carries `STAGE`.
  mix.space.automate("level", automation.scale(clearBeforeDrops(), 0.5 * STAGE));
}
