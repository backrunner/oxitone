import { effect, type MixerChannel, type Project } from "@oxitone/core";
import { growlSupersaw, talkGrowl } from "../instruments/growl-patches.js";
const highpass = (cutoffHz: number) => effect("filter", { mode: 1, slope: 1, cutoffHz, resonance: 0.707 });

/** Talk carries the bass replies and returns for two pickups in the chorus. */
export function createGrowlRack(p: Project, rackBus: MixerChannel) {
  const talk = p.addChannel({
    name: "Growl · talk",
    instrument: talkGrowl(),
    mixerChannelId: rackBus.id,
    level: 1,
    effectChain: [
      highpass(120),
      // The chorus uses these settings. Drop II opens the peaks wider in growl-motion.ts.
      effect("eq", {
        "band1.freqHz": 200,
        "band1.gainDb": -3,
        "band2.freqHz": 300,
        "band2.q": 5,
        "band2.gainDb": 18,
        "band3.freqHz": 2300,
        "band3.q": 5,
        "band3.gainDb": 24,
        "band4.freqHz": 5000,
        "band4.gainDb": -8,
      }),
      effect("distortion", { mode: 1, driveDb: 26, outputDb: -15, toneHz: 11000 }),
      // Eight all-pass stages with their own sweep, against the direction of the vowel.
      effect("phaser", { rateHz: 0.05, depth: 0, centerHz: 1000, feedback: 0.75, stages: 1 }, { mix: 0.4 }),
      effect("multibandDynamics", {
        depth: 0.75,
        time: 0.5,
        upwardDb: 12,
        downwardRatio: 4,
        lowHz: 180,
        lowGainDb: 0,
        highHz: 1800,
        highGainDb: 6,
      }),
      highpass(95),
      effect("spreader", { width: 1.5, amount: 0.6, bassMonoHz: 350 }),
      // Catch the formant peaks after every filter and phase shift.
      effect("clipper", { mode: 0, driveDb: 14, outputDb: -8 }),
    ],
  });
  return { talk };
}

export function createGrowlSaw(p: Project, rackBus: MixerChannel) {
  return p.addChannel({
    name: "Growl · supersaw",
    instrument: growlSupersaw(),
    mixerChannelId: rackBus.id,
    level: 0.96,
    effectChain: [
      // Overlap the formants without doubling the root or the low mids.
      highpass(440),
      effect("eq", {
        "band1.freqHz": 640,
        "band1.gainDb": -3,
        "band2.freqHz": 1240,
        "band2.gainDb": 5.25,
        "band2.q": 0.8,
        "band4.freqHz": 2380,
        "band4.gainDb": 5.5,
      }),
      effect("distortion", { mode: 0, driveDb: 10, outputDb: -8, toneHz: 10500 }, { mix: 0.82 }),
    ],
  });
}
