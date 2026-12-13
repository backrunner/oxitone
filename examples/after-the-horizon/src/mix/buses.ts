import { effect, type Project } from "@oxitone/core";
import type { createDrumMix } from "./drum-mix.js";
import { configureMasterChain, createBassBuses } from "./master-chain.js";
import { inputTrim } from "./gain-staging.js";
import { pianoVoicing } from "./piano-voicing.js";

// The dry path stays time-aligned with the 4x soft clipper. Match the small-signal
// gain and let the drop automation blend in just the rounded peaks.
const peakClip = (driveDb: number) => effect("clipper", { mode: 1, driveDb, outputDb: -driveDb }, { mix: 0 });

export function createBuses(p: Project, percussion: ReturnType<typeof createDrumMix>) {
  // Returns are filtered and duck under their own input, so tails bloom in the gaps.
  const hall = p.addMixerChannel({
    name: "Hall · filtered return",
    inserts: [
      effect("reverb", {
        decaySeconds: 2.5,
        damping: 0.4,
        predelayMs: 30,
        highpassHz: 380,
        lowpassHz: 11000,
        ducking: 0.12,
      }),
    ],
  });
  const echo = p.addMixerChannel({
    name: "Hook · dotted echo",
    inserts: [
      effect("delay", {
        timeBeats: 0.75,
        feedback: 0.36,
        pingPong: 1,
        feedbackFilterHz: 4600,
        highpassHz: 480,
        ducking: 0.45,
        saturation: 0.15,
      }),
    ],
  });
  echo.send(hall, { ratio: 0.18 });
  // Closed in the drops. `drum-motion.ts` opens this send where the kit sits at a distance.
  percussion.drumBus.send(hall, { ratio: 0 });

  // A longer, darker room for the acoustic parts. Nothing ducks it, so piano tails ring through the rests.
  const space = p.addMixerChannel({
    name: "Space · long hall",
    inserts: [
      effect("reverb", {
        decaySeconds: 3.8,
        damping: 0.3,
        predelayMs: 40,
        highpassHz: 260,
        lowpassHz: 12000,
      }),
    ],
  });

  const keysBus = p.addMixerChannel({
    name: "Piano · close and hall pairs",
    inserts: [inputTrim("piano"), ...pianoVoicing()],
  });
  // The Decca pair already contains the early reflections. Leave a single, quieter tail.
  keysBus.send(space, { ratio: 0.43 });
  // About 3 dB of slow compression in the break evens the bowed swells and lifts the quiet builds by
  // 2.5 dB, without touching the attack of the guitar.
  const orchBus = p.addMixerChannel({
    name: "Strings and plucked instruments",
    inserts: [
      effect("busCompressor", { thresholdDb: -25, ratio: 2, attackMs: 20, releaseMs: 200, kneeDb: 6, makeupDb: 2.5 }),
    ],
  });
  orchBus.send(hall, { ratio: 0.12 });
  orchBus.send(space, { ratio: 0.16 });
  const innerBus = p.addMixerChannel({
    name: "Harmony · sustained inner voices",
    inserts: [
      inputTrim("inner"),
      effect("filter", { mode: 1, slope: 1, cutoffHz: 195, resonance: 0.707 }),
      effect("chorus", { rateHz: 0.27, depth: 0.38, delayMs: 19, width: 1.7 }, { mix: 0.34 }),
    ],
  });
  innerBus.send(hall, { ratio: 0.26 });

  // Everything chordal shares one bus, one multiband compressor and one ducking envelope.
  const synthBus = p.addMixerChannel({
    name: "Chords · rhythmic duck",
    inserts: [
      inputTrim("chords"),
      effect("filter", { mode: 1, slope: 1, cutoffHz: 120, resonance: 0.707 }),
      effect("multibandDynamics", { depth: 0.22, time: 1, upwardDb: 8, downwardRatio: 2.5, highGainDb: 1 }),
      effect("eq", {
        "band2.freqHz": 720,
        "band2.q": 0.8,
        "band2.gainDb": -3,
        "band3.freqHz": 3000,
        "band3.q": 0.7,
        "band3.gainDb": 0.5,
        "band4.freqHz": 8000,
        "band4.gainDb": 2.5,
      }),
      effect("stereoImager", { lowHz: 240, highHz: 2400, lowWidth: 0, midWidth: 1.35, highWidth: 1.5 }),
      // Keep the first edge of each stab, then settle the sustained voices.
      effect("busCompressor", {
        thresholdDb: -17,
        ratio: 1.7,
        attackMs: 18,
        releaseMs: 150,
        kneeDb: 6,
        sidechainHpHz: 120,
        makeupDb: 1.7,
      }),
      // The four saw layers occasionally line up. Round those crests before
      // the limiter can turn down the whole chord for the next 60 ms.
      peakClip(0.5),
      effect("limiter", { ceilingDb: -6.3, releaseMs: 60 }),
    ],
  });
  synthBus.send(hall, { ratio: 0.6 });
  // Closed inside the drops. `space-motion.ts` opens these two sends for the last chord and lead note.
  synthBus.send(space, { ratio: 0 });
  const pulseBus = p.addMixerChannel({
    name: "Orbit · pulse and echoes",
    inserts: [effect("filter", { mode: 1, cutoffHz: 180, resonance: 0.707 })],
  });
  pulseBus.send(echo, { ratio: 0.2 });
  pulseBus.send(hall, { ratio: 0.1 });
  pulseBus.send(space, { ratio: 0.12 });
  const leadBus = p.addMixerChannel({
    name: "Hook · center",
    inserts: [
      inputTrim("lead"),
      // Saturating a saw-plus-square stack leaves a DC offset. The high-pass after it removes that.
      effect("saturator", { curve: 0, oversample: 1, driveDb: 4, outputDb: -2.5 }),
      effect("filter", { mode: 1, slope: 1, cutoffHz: 210, resonance: 0.707 }),
      effect("multibandDynamics", { depth: 0.13, upwardDb: 5, downwardRatio: 2 }),
      effect("eq", {
        "band2.freqHz": 900,
        "band2.q": 0.9,
        "band2.gainDb": -2,
        "band3.freqHz": 3100,
        "band3.q": 0.8,
        "band3.gainDb": 0.5,
        "band4.freqHz": 9000,
        "band4.gainDb": 1.2,
      }),
      // Leave the scoop and the velocity accents audible over the sustained chord.
      effect("compressor", { thresholdDb: -14, ratio: 2, attackMs: 13, releaseMs: 95, kneeDb: 6, makeupDb: 2.5 }),
      peakClip(1.5),
      effect("limiter", { ceilingDb: -7.3, releaseMs: 60 }),
    ],
  });
  leadBus.send(hall, { ratio: 0.5 });
  leadBus.send(echo, { ratio: 0.07 });
  leadBus.send(space, { ratio: 0 });
  const voxBus = p.addMixerChannel({
    name: "Voice · chopped vowel",
    inserts: [
      effect("filter", { mode: 1, cutoffHz: 260, resonance: 0.707 }),
      effect("chorus", { rateHz: 0.6, depth: 0.3, delayMs: 12, width: 1.6, voices: 1 }, { mix: 0.3 }),
    ],
  });
  voxBus.send(hall, { ratio: 0.3 });
  voxBus.send(echo, { ratio: 0.26 });
  const fxBus = p.addMixerChannel({
    name: "Transitions · risers and impacts",
    inserts: [effect("filter", { mode: 1, cutoffHz: 160, resonance: 0.707 })],
  });
  fxBus.send(hall, { ratio: 0.3 });
  fxBus.send(space, { ratio: 0.14 });
  fxBus.send(echo, { ratio: 0 });

  const bassBuses = createBassBuses(p, percussion);
  configureMasterChain(p);
  return { hall, echo, space, keysBus, orchBus, innerBus, synthBus, pulseBus, leadBus, voxBus, fxBus, ...bassBuses };
}
