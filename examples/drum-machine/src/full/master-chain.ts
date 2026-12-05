import { effect, type Project } from "@oxitone/core";
import type { createDrumMix } from "./drum-mix.js";
import { automation } from "./shared.js";

const hp24 = (cutoffHz: number) => effect("filter", { mode: 1, slope: 1, cutoffHz, resonance: 0.707 });
const lp24 = (cutoffHz: number) => effect("filter", { mode: 0, slope: 1, cutoffHz, resonance: 0.707 });

/** Dedicated low-end buses separating pure mono sub, harmonic chest weight, and sidechained growls. */
export function createBassBuses(p: Project, percussion: ReturnType<typeof createDrumMix>) {
  const subBus = p.addMixerChannel({
    name: "Sub · short kick duck",
    inserts: [
      hp24(26),
      effect("bassContour", {
        crossoverHz: 115,
        punch: 0.25,
        contourHz: 46,
        boostDb: 2.0,
        cutDb: 1.4,
        monoStrength: 1,
      }),
      lp24(115),
    ],
  });
  const lowBus = p.addMixerChannel({
    name: "Bassline · harmonic foundation",
    inserts: [
      hp24(88),
      effect("bassEnhancer", {
        frequencyHz: 105,
        harmonics: 0.68,
        driveDb: 8.0,
        character: 0.3,
        subAmount: 0.1,
        rumbleHz: 50,
        dryLow: 0.8,
        outputDb: 0.5,
      }),
      effect("warmth", { character: 1, driveDb: 5.0, bodyHz: 155, bodyDb: 2.0, amount: 0.6, outputDb: 0 }),
      effect("filter", { mode: 0, slope: 0, cutoffHz: 980, resonance: 0.707 }),
      effect("stereoImager", { lowHz: 220, highHz: 2500, lowWidth: 0, midWidth: 0.65, highWidth: 0.8 }),
    ],
  });
  const bassBus = p.addMixerChannel({
    name: "Mid bass · kick sidechain",
    inserts: [
      hp24(135),
      effect("multibandDynamics", {
        depth: 0.42,
        upwardDb: 10,
        downwardRatio: 3.2,
        time: 0.65,
        lowHz: 220,
        highHz: 2800,
        midGainDb: 1.2,
        highGainDb: 0.6,
        outputDb: -0.5,
      }),
      effect("exciter", {
        lowHz: 220,
        highHz: 2600,
        midDriveDb: 6,
        midAmount: 0.32,
        highDriveDb: 5,
        highAmount: 0.24,
        color: -0.25,
        lowpassHz: 14500,
      }),
      effect("compressor", { thresholdDb: -20, ratio: 4.5, attackMs: 0.2, releaseMs: 58, kneeDb: 4, makeupDb: 1.5 }),
      effect("stereoImager", { lowHz: 200, highHz: 2600, lowWidth: 0, midWidth: 1.12, highWidth: 1.24 }),
    ],
  });
  percussion.kickBus.send(bassBus, { ratio: 1, sidechain: true });
  percussion.snareBus.send(bassBus, { ratio: 0.9, sidechain: true });
  return { subBus, lowBus, bassBus };
}

/** 8-stage mastering chain with macro-section gain staging so Drops I & II peak the song's energy arc. */
export function configureMasterChain(p: Project) {
  p.master.inserts = [
    hp24(24),
    effect("spectralBalancer", {
      amount: 0.2,
      profile: 0,
      mode: 0,
      crestDb: 9,
      speed: 0.45,
      focusLowHz: 90,
      focusHighHz: 12000,
    }),
    effect("dynamicEq", {
      "band2.freqHz": 275,
      "band2.q": 1.1,
      "band2.gainDb": -0.6,
      "band2.dynDb": -1.6,
      "band2.thresholdDb": -16,
      "band3.freqHz": 4100,
      "band3.q": 1.4,
      "band3.gainDb": 0,
      "band3.dynDb": -1.5,
      "band3.thresholdDb": -15,
      "band4.freqHz": 11000,
      "band4.q": 0.7,
      "band4.gainDb": 0.8,
      "band4.dynDb": 0,
      "band4.thresholdDb": 0,
      attackMs: 8,
      releaseMs: 110,
    }),
    effect("busCompressor", {
      thresholdDb: -14,
      ratio: 2.0,
      attackMs: 28,
      releaseMs: 120,
      autoRelease: 1,
      kneeDb: 6,
      sidechainHpHz: 115,
      stereoLink: 0.92,
      parallelMix: 0.72,
      makeupDb: 1.2,
    }),
    effect("warmth", { character: 1, driveDb: 1.8, bodyHz: 95, bodyDb: 0.5, silk: 0.22, amount: 0.32, outputDb: -0.4 }),
    effect("stereoImager", { lowHz: 140, highHz: 3400, lowWidth: 0, midWidth: 1.04, highWidth: 1.14, stereoize: 0 }),
    effect("maximizer", { thresholdDb: -4.2, ceilingDb: -1.3, character: 0.2, releaseMs: 85, stereoLink: 0.92 }),
    effect("limiter", { inputDb: 6.8, ceilingDb: -0.7, releaseMs: 65, sidechainHighpassHz: 75 }),
  ];
  // Macro dynamic staging: intimate breaks/reprises step back while Drop I and Drop II command peak energy.
  const inputDb: [number, number][] = [
    [0, 6.5],
    [32, 6.8],
    [95.08, 7.2],
    [95.35, 7.0],
    [160, 7.0],
    [161, 3.8],
    [220, 3.8],
    [224, 5.8],
    [287.08, 7.4],
    [287.35, 7.6],
    [352, 7.6],
    [353, 3.2],
    [382, 3.2],
    [384, 4.2],
    [416, 4.2],
  ];
  p.master.automate(
    "insert.7.parameter.inputDb",
    automation.polyline(inputDb.map(([beat, db]) => ({ beat, value: (db + 12) / 36 }))),
  );
}
