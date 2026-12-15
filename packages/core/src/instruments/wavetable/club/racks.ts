import { effect } from "../../../channels/effects.js";

export function multiband(depth: number, lift: number, split = 3600) {
  return effect("multibandDynamics", {
    depth,
    highGainDb: lift,
    lowHz: 145,
    highHz: split,
    time: 0.71,
    upwardDb: 9,
    downwardRatio: 4.1,
  });
}

export function focus(width: number) {
  return effect("spreader", { bassMonoHz: 155, width, amount: 0.55 });
}

export function drive(mode: 0 | 1 | 2 | 3, driveDb: number, mix: number) {
  return effect("distortion", { mode, driveDb, outputDb: -driveDb * 0.56, toneHz: 14800 }, { mix });
}
