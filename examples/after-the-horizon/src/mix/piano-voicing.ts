import { effect } from "@oxitone/core";

/**
 * The insert chain of the piano bus. The close pair arrives nearly mono and the hall pair wide, so
 * the chain shapes tone and dynamics and leaves the stereo image as recorded.
 */
export const pianoVoicing = () => [
  effect("filter", { mode: 1, cutoffHz: 65, resonance: 0.707 }),
  // A close-miked grand is thick around 300 Hz. This Yamaha has less presence between 1 and 4 kHz
  // than a concert Steinway, and the softer dynamics are darker still, so the lift at 3 kHz is
  // broad and strong and the air above 8 kHz comes up by 7 dB.
  effect("eq", {
    "band1.freqHz": 200,
    "band1.gainDb": -4,
    "band2.freqHz": 280,
    "band2.q": 0.8,
    "band2.gainDb": -3.5,
    "band3.freqHz": 3000,
    "band3.q": 0.7,
    "band3.gainDb": 7,
    "band4.freqHz": 8000,
    "band4.gainDb": 7,
  }),
  // Under a close microphone the hammer of some keys stands 6 dB higher above its string than on
  // others. A limiter that recovers in 10 ms brings those hammers to one height and leaves the
  // ringing note alone, so the compressor behind it treats every key alike.
  effect("limiter", { ceilingDb: -9.8, releaseMs: 10 }),
  // Pop piano compression: 3:1 brings chords and single notes close together and the make-up gain
  // lifts the ringing strings toward the attack, while a firm stroke still stands above a light one.
  effect("compressor", { thresholdDb: -24, ratio: 3, attackMs: 8, releaseMs: 180, kneeDb: 8, makeupDb: 6 }),
  // What remains above the compressor on a full chord is held here, so the piano can sit forward
  // without driving the master limiter.
  effect("limiter", { ceilingDb: -8.8, releaseMs: 80 }),
];
