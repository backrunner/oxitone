import type { RackVoice } from "../mix/growl-rack.js";
import type { Bend, Gesture } from "./gestures.js";

/** One edit of the bass line. `key` is in semitones above the root of the bar. */
export interface Cut {
  voice: RackVoice;
  start: number;
  length: number;
  gesture: Gesture;
  key: number;
  pulses: number;
  bend?: Bend;
}

interface CutOptions {
  key?: number;
  pulses?: number;
  bend?: Bend;
}

export const cut = (
  voice: RackVoice,
  start: number,
  length: number,
  gesture: Gesture,
  { key = 0, pulses = 1, bend }: CutOptions = {},
): Cut => ({ voice, start, length, gesture, key, pulses, ...(bend && { bend }) });

/** Retrigger one cut on an even grid, climbing by `step` semitones. */
export const stutter = (
  voice: RackVoice,
  start: number,
  count: number,
  grid: number,
  gesture: Gesture,
  step = 0,
  key = 0,
) =>
  Array.from({ length: count }, (_, i) => cut(voice, start + i * grid, grid * 0.86, gesture, { key: key + i * step }));

/** Sixteenths or thirty-seconds through chord degrees, written in semitones above the root. */
export const arp = (start: number, grid: number, keys: readonly number[]) =>
  keys.map((key, i) => cut("chip", start + i * grid, grid * 0.8, "aaa", { key }));
