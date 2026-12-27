import { builds, hzPerBeat } from "../score/form.js";
import { kickLevel } from "../mix/drum-mix.js";
import { channelStage, under } from "../mix/gain-staging.js";
import type { Channel } from "@oxitone/core";
import type { Mix } from "../mix/mix.js";
import { automation, hz, logScale } from "../shared.js";

type Shape = readonly (readonly [offsetBeats: number, value: number])[];

/** Repeat one shape, written in beats from the start of a build, at both builds. */
function perBuild(shape: Shape, normalize: (value: number) => number) {
  return automation.polyline([
    { beat: 0, value: normalize(shape[0]![1]) },
    ...builds.flatMap(({ start }) =>
      shape.map(([offset, value]) => ({ beat: start * 4 + offset, value: normalize(value) })),
    ),
  ]);
}

const linear = (min: number, max: number) => (value: number) => (value - min) / (max - min);

/** A channel fader in 0…2 of physical gain, carrying the channel's stage factor. */
const fader = (channel: Channel) => (gain: number) => linear(0, 2)(gain * channelStage(channel));

/** The rise is the last eight bars of each sixteen-bar build: beats 32…64. Beat 63 onward is silent. */
export function applyBuildMotion(mix: Mix) {
  const d = mix.percussion;
  // The roll climbs a fourth and tightens while it doubles its speed.
  d.roll.automate(
    "snareTune",
    perBuild(
      [
        [0, 178],
        [32, 178],
        [60, 238],
        [63, 268],
        [64, 178],
      ],
      linear(100, 320),
    ),
  );
  d.roll.automate(
    "snareDecay",
    perBuild(
      [
        [0, 0.86],
        [32, 0.86],
        [62, 0.38],
        [64, 0.86],
      ],
      linear(0.25, 2),
    ),
  );
  d.roll.automate(
    "level",
    perBuild(
      [
        [0, 0.5],
        [32, 0.5],
        [62, 0.95],
        [64, 0.5],
      ],
      (gain) => fader(d.roll)(gain * under("build")),
    ),
  );

  // A sampled kick loses little level at low velocity. Its fader makes the pulse under the roll light.
  d.kick.automate(
    "level",
    perBuild(
      [
        [0, kickLevel],
        [31.9, kickLevel],
        [32, kickLevel * 0.5],
        [62, kickLevel * 0.62],
        [63.9, kickLevel * 0.62],
        [64, kickLevel],
      ],
      fader(d.kick),
    ),
  );

  // Thin the kick out under the roll. The sub of the drop is then the first low note in four bars.
  const shelf = d.kickBus.inserts.findIndex((fx) => fx.pluginId === "oxitone.eq");
  const kickShelf = [
    [0, 2.5],
    [40, 2.5],
    [58, -20],
    [63.7, -20],
    [64, 2.5],
  ] as const;
  d.kickBus.automate(`insert.${shelf}.parameter.band1.gainDb`, perBuild(kickShelf, linear(-24, 24)));

  // Noise: the band-pass climbs four octaves and the fader follows it.
  mix.lift.automate(
    "filter.cutoff",
    perBuild(
      [
        [0, 600],
        [32, 600],
        [62.9, 9500],
        [64, 600],
      ],
      hz,
    ),
  );
  mix.lift.automate(
    "level",
    perBuild(
      [
        [0, 0.05],
        [32, 0.05],
        [48, 0.31],
        [57, 0.54],
        [62.9, 0.73],
        [64, 0.05],
      ],
      fader(mix.lift),
    ),
  );

  // Saws: one octave of pitch through macro 1 while the tremolo accelerates from eighths to thirty-seconds.
  mix.riser.automate(
    "macro1",
    perBuild(
      [
        [0, 0],
        [32, 0],
        [62.9, 0.5],
        [64, 0],
      ],
      linear(0, 1),
    ),
  );
  mix.riser.automate(
    "lfo.rateHz",
    perBuild(
      [
        [0, hzPerBeat * 2],
        [32, hzPerBeat * 2],
        [46, hzPerBeat * 2],
        [48, hzPerBeat * 4],
        [55, hzPerBeat * 4],
        [56, hzPerBeat * 6],
        [59, hzPerBeat * 6],
        [60, hzPerBeat * 8],
        [62.9, hzPerBeat * 8],
        [64, hzPerBeat * 2],
      ],
      (rate) => logScale(rate, 0.01, 30),
    ),
  );
  mix.riser.automate(
    "level",
    perBuild(
      [
        [0, 0.04],
        [32, 0.04],
        [48, 0.31],
        [60, 0.52],
        [62.9, 0.59],
        [64, 0.04],
      ],
      fader(mix.riser),
    ),
  );
}
