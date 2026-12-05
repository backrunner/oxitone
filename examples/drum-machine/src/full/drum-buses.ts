import { effect, type Project } from "@oxitone/core";

const hp24 = (cutoffHz: number) => effect("filter", { mode: 1, slope: 1, cutoffHz, resonance: 0.707 });

/** Dedicated drum sub-buses: gated studio room, contoured kick, multiband-transient snare, airy tops, and build group. */
export function createDrumBuses(p: Project) {
  const room = p.addMixerChannel({
    name: "Drum room · gated-size space",
    inserts: [
      effect("convolver", { predelayMs: 10, highpassHz: 650, lowpassHz: 7600 }, { mix: 0.5 }),
      effect("reverb", {
        decaySeconds: 0.44,
        damping: 0.56,
        predelayMs: 14,
        highpassHz: 850,
        lowpassHz: 7800,
        width: 1.3,
      }),
      effect("gate", { thresholdDb: -44, attackMs: 0.5, holdMs: 70, releaseMs: 110, rangeDb: -32 }),
    ],
  });
  const kickBus = p.addMixerChannel({
    name: "Kick · detector",
    inserts: [
      hp24(28),
      effect("bassContour", {
        crossoverHz: 140,
        punch: 0.45,
        contourHz: 54,
        boostDb: 2.6,
        cutDb: 2.2,
        monoStrength: 1,
      }),
      effect("transientShaper", { attackDb: 3.5, sustainDb: -1.4, attackMs: 2.5, releaseMs: 70 }),
      effect("warmth", { character: 1, driveDb: 3.2, bodyHz: 62, bodyDb: 1.2, silk: 0.15, amount: 0.42 }),
      effect("clipper", { mode: 0, driveDb: 2.4, outputDb: -0.8 }),
    ],
  });
  const snareBus = p.addMixerChannel({
    name: "Snare · body / crack / tail",
    inserts: [
      hp24(125),
      effect("eq", {
        "band2.freqHz": 192,
        "band2.q": 1.05,
        "band2.gainDb": 2.4,
        "band3.freqHz": 2650,
        "band3.q": 0.85,
        "band3.gainDb": 2.1,
        "band4.freqHz": 8600,
        "band4.gainDb": 1.6,
      }),
      effect("multibandTransient", {
        lowHz: 260,
        highHz: 2800,
        lowAttackDb: 2.4,
        lowSustainDb: -0.8,
        midAttackDb: 3.8,
        midSustainDb: 1.2,
        highAttackDb: 2.8,
        highSustainDb: 1.8,
        clip: 1,
      }),
      effect("busCompressor", {
        thresholdDb: -15,
        ratio: 2.5,
        attackMs: 18,
        releaseMs: 85,
        autoRelease: 1,
        sidechainHpHz: 150,
        parallelMix: 0.65,
        makeupDb: 2.2,
      }),
      effect("clipper", { mode: 0, driveDb: 2.5, outputDb: -1.0 }),
    ],
  });
  snareBus.send(room, { ratio: 0.22 });
  const topBus = p.addMixerChannel({
    name: "Tops · hats / ride / shaker",
    level: 1.35,
    inserts: [
      hp24(2100),
      effect("deEsser", { frequencyHz: 7600, q: 2.2, thresholdDb: -22, maxReductionDb: 4.5, releaseMs: 35, mode: 0 }),
      effect("exciter", { lowHz: 450, highHz: 5500, highDriveDb: 5, highAmount: 0.26, color: 0.25, lowpassHz: 16500 }),
      effect("stereoImager", {
        lowHz: 300,
        highHz: 4500,
        lowWidth: 0,
        midWidth: 1.08,
        highWidth: 1.24,
        stereoize: 0.14,
        stereoizeMs: 4.5,
      }),
    ],
  });
  topBus.send(room, { ratio: 0.08 });
  const buildBus = p.addMixerChannel({
    name: "Build · rolls / risers / fills",
    inserts: [
      effect("filter", { mode: 1, slope: 0, cutoffHz: 120, resonance: 0.707 }),
      effect("compactor", { thresholdDb: -24, upwardDb: 4, transient: 0.12, attackMs: 6, releaseMs: 55 }, { mix: 0.4 }),
      effect("stereoImager", { lowHz: 180, highHz: 3200, lowWidth: 0, midWidth: 1.08, highWidth: 1.2 }),
    ],
  });
  buildBus.send(room, { ratio: 0.12 });
  return { room, kickBus, snareBus, topBus, buildBus };
}
