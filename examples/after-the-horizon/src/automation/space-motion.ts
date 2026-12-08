import { dropStarts, seams } from "../score/form.js";
import type { Mix } from "../mix/mix.js";
import { automation } from "../shared.js";
import { STAGE } from "../mix/gain-staging.js";

/**
 * A gain that is 1 everywhere except the empty beat before each drop, where a reverb return would
 * otherwise ring through the silence. It closes after the last note and opens again on the downbeat.
 */
export const clearBeforeDrops = () =>
  automation.polyline([
    { beat: 0, value: 1 },
    ...dropStarts.flatMap((bar) => [
      { beat: bar * 4 - 1.6, value: 1 },
      { beat: bar * 4 - 0.9, value: 0.08 },
      { beat: bar * 4 - 0.05, value: 0.08 },
      { beat: bar * 4, value: 1 },
    ]),
  ]);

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

  // Bus level is normalized 0…1 for a physical gain of 0…2. Every bus fader carries `STAGE`.
  mix.space.automate("level", automation.scale(clearBeforeDrops(), 0.5 * STAGE));
}
