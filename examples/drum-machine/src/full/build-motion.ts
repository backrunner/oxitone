import type { createDrumMix } from "./drum-mix.js";
import { automation } from "./shared.js";

const hz = (value: number) => Math.log(value / 20) / Math.log(1000);

/** Build percussion automation: tightening snare decay, rising pitch/HPF, and clean pre-drop silence. */
export function applyBuildMotion(d: ReturnType<typeof createDrumMix>) {
  const ramp = (values: readonly [number, number][]) =>
    automation.polyline([
      { beat: 0, value: values[0]![1] },
      ...[32, 224].flatMap((start) => values.map(([offset, value]) => ({ beat: start + offset, value }))),
    ]);
  d.roll.automate(
    "snareTune",
    ramp([
      [0, (165 - 100) / 220],
      [32, (190 - 100) / 220],
      [48, (248 - 100) / 220],
      [60, (308 - 100) / 220],
      [64, (165 - 100) / 220],
    ]),
  );
  d.roll.automate(
    "snareDecay",
    ramp([
      [0, (0.95 - 0.25) / 1.75],
      [48, (0.62 - 0.25) / 1.75],
      [62, (0.34 - 0.25) / 1.75],
      [64, (0.95 - 0.25) / 1.75],
    ]),
  );
  d.buildBus.automate(
    "insert.0.parameter.cutoffHz",
    ramp([
      [0, hz(120)],
      [48, hz(195)],
      [62.8, hz(680)],
      [64, hz(120)],
    ]),
  );
  d.buildBus.automate(
    "level",
    ramp([
      [0, 0.44],
      [32, 0.5],
      [56, 0.56],
      [62.92, 0.56],
      [63.05, 0],
      [63.98, 0],
      [64, 0.5],
    ]),
  );
  d.riser.automate(
    "oscA.pitch",
    ramp([
      [0, 0.25],
      [32, 0.25],
      [62.9, 0.82],
      [64, 0.25],
    ]),
  );
  d.riser.automate(
    "filter.cutoff",
    ramp([
      [0, hz(1500)],
      [32, hz(1600)],
      [62.9, hz(12500)],
      [64, hz(1500)],
    ]),
  );
}
