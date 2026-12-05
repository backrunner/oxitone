import { effect, type Project } from "@oxitone/core";
import type { createDrumMix } from "./drum-mix.js";
import { configureMasterChain, createBassBuses } from "./master-chain.js";

const hp24 = (cutoffHz: number) => effect("filter", { mode: 1, slope: 1, cutoffHz, resonance: 0.707 });

/** Harmonic/melodic group buses and ducked spatial returns feeding the master chain. */
export function createBuses(p: Project, percussion: ReturnType<typeof createDrumMix>) {
  const music = p.addMixerChannel({
    name: "Music · rhythmic duck",
    inserts: [
      effect("dynamicEq", {
        "band1.freqHz": 145,
        "band1.q": 0.9,
        "band1.gainDb": -1.2,
        "band1.dynDb": -3.0,
        "band1.thresholdDb": -18,
        "band2.freqHz": 330,
        "band2.q": 1.1,
        "band2.gainDb": -1.0,
        "band2.dynDb": -2.2,
        "band2.thresholdDb": -16,
        "band3.freqHz": 3600,
        "band3.q": 1.4,
        "band3.gainDb": 0,
        "band3.dynDb": -1.8,
        "band3.thresholdDb": -14,
        attackMs: 5,
        releaseMs: 90,
      }),
      effect("busCompressor", {
        thresholdDb: -16,
        ratio: 1.8,
        attackMs: 15,
        releaseMs: 110,
        autoRelease: 1,
        sidechainHpHz: 160,
        parallelMix: 0.55,
        makeupDb: 1.0,
      }),
    ],
  });
  const hall = p.addMixerChannel({
    name: "Sky hall · ducked return",
    inserts: [
      effect("isolator", {
        lowHz: 320,
        highHz: 6800,
        lowGainDb: -18,
        highGainDb: -2.5,
        highpassHz: 340,
        lowpassHz: 9500,
      }),
      effect("reverb", {
        decaySeconds: 2.6,
        damping: 0.52,
        predelayMs: 30,
        highpassHz: 380,
        lowpassHz: 7800,
        ducking: 0.35,
        width: 1.32,
      }),
    ],
  });
  const shimmerVerb = p.addMixerChannel({
    name: "Cathedral shimmer · wide air",
    inserts: [
      hp24(480),
      effect("pitchShifter", { semitones: 12, cents: 4, mode: 0, outputDb: -4 }, { mix: 0.34 }),
      effect("reverb", {
        decaySeconds: 3.8,
        damping: 0.45,
        predelayMs: 42,
        highpassHz: 520,
        lowpassHz: 9200,
        ducking: 0.42,
        width: 1.45,
      }),
    ],
  });
  const echo = p.addMixerChannel({
    name: "Ping-pong · ducked return",
    inserts: [
      hp24(460),
      effect("delay", {
        timeBeats: 0.75,
        feedback: 0.38,
        pingPong: 1,
        feedbackFilterHz: 5400,
        highpassHz: 450,
        ducking: 0.4,
        stereoOffset: 0.04,
        saturation: 0.25,
        modRateHz: 0.45,
        modDepth: 0.18,
      }),
    ],
  });
  echo.send(hall, { ratio: 0.18 });
  const throws = p.addMixerChannel({
    name: "Hook · phrase delay throws",
    inserts: [
      hp24(560),
      effect("delay", {
        timeBeats: 0.5,
        feedback: 0.52,
        pingPong: 1,
        feedbackFilterHz: 5200,
        highpassHz: 540,
        ducking: 0.24,
        saturation: 0.35,
        modRateHz: 0.6,
        modDepth: 0.22,
      }),
      effect(
        "reverb",
        { decaySeconds: 2.2, damping: 0.5, predelayMs: 18, highpassHz: 500, lowpassHz: 7600, width: 1.35 },
        { mix: 0.32 },
      ),
    ],
  });

  const keysBus = p.addMixerChannel({
    name: "Piano / plucks",
    masterSendRatio: 0,
    inserts: [
      effect("warmth", { character: 2, driveDb: 2.2, bodyHz: 240, bodyDb: 0.8, silk: 0.25, amount: 0.45 }),
      effect("compressor", { thresholdDb: -18, ratio: 2.0, attackMs: 14, releaseMs: 140, kneeDb: 6, makeupDb: 1.2 }),
    ],
  });
  keysBus.send(music, { ratio: 1 });
  keysBus.send(hall, { ratio: 0.24 });
  keysBus.send(echo, { ratio: 0.16 });
  keysBus.send(shimmerVerb, { ratio: 0.12 });

  const orchBus = p.addMixerChannel({
    name: "Strings / guitar / harp",
    masterSendRatio: 0,
    inserts: [
      effect("eq", {
        "band1.freqHz": 115,
        "band1.gainDb": -2.5,
        "band2.freqHz": 360,
        "band2.q": 0.9,
        "band2.gainDb": -1.2,
        "band4.freqHz": 7600,
        "band4.gainDb": 1.4,
      }),
      effect("warmth", { character: 0, driveDb: 2.0, silk: 0.3, amount: 0.38 }),
      effect("stereoImager", { lowHz: 180, highHz: 3600, lowWidth: 0, midWidth: 1.12, highWidth: 1.26 }),
    ],
  });
  orchBus.send(music, { ratio: 1 });
  orchBus.send(hall, { ratio: 0.28 });
  orchBus.send(shimmerVerb, { ratio: 0.24 });
  orchBus.send(echo, { ratio: 0.1 });

  const synthBus = p.addMixerChannel({
    name: "Supersaw stack",
    masterSendRatio: 0,
    inserts: [
      hp24(165),
      effect("dynamicEq", {
        "band2.freqHz": 310,
        "band2.q": 1.1,
        "band2.gainDb": -1.4,
        "band2.dynDb": -2.0,
        "band2.thresholdDb": -16,
        "band3.freqHz": 2400,
        "band3.q": 1.0,
        "band3.gainDb": -1.0,
        "band3.dynDb": -1.8,
        "band3.thresholdDb": -15,
        attackMs: 6,
        releaseMs: 95,
      }),
      effect("multibandDynamics", {
        depth: 0.32,
        upwardDb: 7.5,
        downwardRatio: 2.6,
        time: 1.0,
        lowHz: 240,
        highHz: 3400,
        highGainDb: 0.5,
      }),
      effect("exciter", {
        lowHz: 260,
        highHz: 4200,
        midDriveDb: 3.5,
        midAmount: 0.18,
        highDriveDb: 5.5,
        highAmount: 0.26,
        color: 0.2,
        lowpassHz: 16800,
      }),
      effect("stereoImager", {
        lowHz: 220,
        highHz: 3200,
        lowWidth: 0,
        midWidth: 1.14,
        highWidth: 1.34,
        stereoize: 0.15,
        stereoizeMs: 5.5,
      }),
    ],
  });
  synthBus.send(music, { ratio: 1 });
  synthBus.send(hall, { ratio: 0.15 });
  synthBus.send(shimmerVerb, { ratio: 0.1 });

  const leadBus = p.addMixerChannel({
    name: "Hook / answers",
    masterSendRatio: 0,
    inserts: [
      hp24(260),
      effect("eq", {
        "band2.freqHz": 420,
        "band2.q": 1.0,
        "band2.gainDb": -1.2,
        "band3.freqHz": 2450,
        "band3.q": 0.85,
        "band3.gainDb": 2.2,
        "band4.freqHz": 8200,
        "band4.gainDb": 1.5,
      }),
      effect("busCompressor", {
        thresholdDb: -16,
        ratio: 2.4,
        attackMs: 8,
        releaseMs: 95,
        autoRelease: 1,
        parallelMix: 0.7,
        makeupDb: 1.8,
      }),
      effect("deEsser", { frequencyHz: 6800, q: 2.0, thresholdDb: -20, maxReductionDb: 4, releaseMs: 40, mode: 0 }),
    ],
  });
  leadBus.send(music, { ratio: 1 });
  leadBus.send(echo, { ratio: 0.22 });
  leadBus.send(hall, { ratio: 0.16 });
  leadBus.send(shimmerVerb, { ratio: 0.14 });
  leadBus.send(throws, { ratio: 0.25 });

  const bassBuses = createBassBuses(p, percussion);
  configureMasterChain(p);

  return {
    music,
    hall,
    shimmerVerb,
    echo,
    throws,
    keysBus,
    orchBus,
    synthBus,
    leadBus,
    ...bassBuses,
  };
}
