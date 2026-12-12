import { effect } from "@oxitone/core";

/** Leave the hammer and string in proportion across the softer and harder recordings. */
export const pianoVoicing = () => [
  effect("filter", { mode: 1, cutoffHz: 60, resonance: 0.707 }),
  effect("eq", {
    "band1.freqHz": 180,
    "band1.gainDb": -2,
    "band2.freqHz": 285,
    "band2.q": 0.85,
    "band2.gainDb": -2.5,
    "band3.freqHz": 2500,
    "band3.q": 0.7,
    "band3.gainDb": 2.5,
    "band4.freqHz": 8000,
    "band4.gainDb": 1.5,
  }),
  effect("compressor", { thresholdDb: -23, ratio: 2, attackMs: 15, releaseMs: 125, kneeDb: 8, makeupDb: 4.5 }),
  // Catch only the peaks of full chords. Keep a single lookahead stage on the piano bus.
  effect("limiter", { ceilingDb: -10, releaseMs: 55 }),
];
