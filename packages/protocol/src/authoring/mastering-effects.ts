import { z } from "zod";

const n = (min: number, max: number) => z.number().finite().min(min).max(max).optional();
const e = (max: number) => z.number().int().min(0).max(max).optional();

export const masteringEffectParameterSchemas = {
  stereoImager: z
    .object({
      lowHz: n(40, 500),
      highHz: n(1000, 10000),
      lowWidth: n(0, 2),
      midWidth: n(0, 2),
      highWidth: n(0, 2),
      stereoize: n(0, 1),
      stereoizeMs: n(1, 15),
      outputDb: n(-24, 12),
    })
    .strict(),
  dynamicEq: z
    .object({
      "band1.freqHz": n(20, 600),
      "band1.q": n(0.3, 8),
      "band1.gainDb": n(-18, 18),
      "band1.dynDb": n(-18, 18),
      "band1.thresholdDb": n(-48, 0),
      "band2.freqHz": n(80, 4000),
      "band2.q": n(0.2, 16),
      "band2.gainDb": n(-18, 18),
      "band2.dynDb": n(-18, 18),
      "band2.thresholdDb": n(-48, 0),
      "band3.freqHz": n(400, 12000),
      "band3.q": n(0.2, 16),
      "band3.gainDb": n(-18, 18),
      "band3.dynDb": n(-18, 18),
      "band3.thresholdDb": n(-48, 0),
      "band4.freqHz": n(1500, 20000),
      "band4.q": n(0.3, 8),
      "band4.gainDb": n(-18, 18),
      "band4.dynDb": n(-18, 18),
      "band4.thresholdDb": n(-48, 0),
      attackMs: n(0.5, 100),
      releaseMs: n(10, 1000),
      outputDb: n(-24, 12),
    })
    .strict(),
  multibandTransient: z
    .object({
      lowHz: n(50, 500),
      highHz: n(1000, 10000),
      lowAttackDb: n(-18, 18),
      lowSustainDb: n(-18, 18),
      midAttackDb: n(-18, 18),
      midSustainDb: n(-18, 18),
      highAttackDb: n(-18, 18),
      highSustainDb: n(-18, 18),
      attackMs: n(0.5, 50),
      releaseMs: n(10, 1000),
      clip: e(1),
      outputDb: n(-24, 12),
    })
    .strict(),
  spectralBalancer: z
    .object({
      amount: n(0, 1),
      profile: e(2),
      mode: e(1),
      crestDb: n(0, 18),
      speed: n(0, 1),
      focusLowHz: n(20, 1000),
      focusHighHz: n(2000, 20000),
      delta: e(1),
      outputDb: n(-24, 12),
    })
    .strict(),
  busCompressor: z
    .object({
      thresholdDb: n(-48, 0),
      ratio: n(1.2, 20),
      attackMs: n(0.1, 100),
      releaseMs: n(20, 2000),
      autoRelease: e(1),
      kneeDb: n(0, 18),
      sidechainHpHz: n(20, 500),
      stereoLink: n(0, 1),
      parallelMix: n(0, 1),
      makeupDb: n(-12, 24),
    })
    .strict(),
  warmth: z
    .object({
      driveDb: n(0, 24),
      character: e(2),
      bodyDb: n(-6, 9),
      bodyHz: n(60, 600),
      silk: n(-1, 1),
      amount: n(0, 1),
      outputDb: n(-24, 12),
    })
    .strict(),
  bassEnhancer: z
    .object({
      frequencyHz: n(40, 250),
      harmonics: n(0, 1),
      driveDb: n(0, 24),
      character: n(-1, 1),
      subAmount: n(0, 1),
      rumbleHz: n(20, 60),
      dryLow: n(0, 1),
      outputDb: n(-24, 12),
    })
    .strict(),
  bassContour: z
    .object({
      crossoverHz: n(60, 350),
      punch: n(-1, 1),
      contourHz: n(30, 120),
      boostDb: n(0, 12),
      cutDb: n(0, 12),
      monoStrength: n(0, 1),
      listenLow: e(1),
      outputDb: n(-24, 12),
    })
    .strict(),
  exciter: z
    .object({
      lowHz: n(60, 500),
      highHz: n(1000, 10000),
      lowDriveDb: n(0, 30),
      lowAmount: n(0, 1),
      midDriveDb: n(0, 30),
      midAmount: n(0, 1),
      highDriveDb: n(0, 30),
      highAmount: n(0, 1),
      color: n(-1, 1),
      lowpassHz: n(4000, 20000),
      outputDb: n(-24, 12),
    })
    .strict(),
  tape: z
    .object({
      speed: e(1),
      driveDb: n(0, 24),
      bias: n(-1, 1),
      headBumpDb: n(0, 9),
      headBumpHz: n(40, 150),
      hfComp: n(0, 1),
      toneHz: n(1000, 20000),
      wow: n(0, 1),
      flutter: n(0, 1),
      crosstalk: n(0, 0.2),
      outputDb: n(-24, 12),
    })
    .strict(),
  isolator: z
    .object({
      lowHz: n(60, 600),
      highHz: n(1000, 10000),
      lowGainDb: n(-48, 12),
      midGainDb: n(-48, 12),
      highGainDb: n(-48, 12),
      lowKill: e(1),
      midKill: e(1),
      highKill: e(1),
      highpassHz: n(20, 2000),
      lowpassHz: n(1000, 20000),
      outputDb: n(-24, 12),
    })
    .strict(),
  pitchShifter: z
    .object({
      semitones: n(-24, 24),
      cents: n(-100, 100),
      outputDb: n(-24, 12),
      mode: e(2),
      sourceHz: n(20, 4000),
      targetHz: n(20, 4000),
      shiftHz: n(-2000, 2000),
    })
    .strict(),
} as const;

export const masteringEffectPluginIds = {
  stereoImager: "oxitone.stereo-imager",
  dynamicEq: "oxitone.dynamic-eq",
  multibandTransient: "oxitone.multiband-transient",
  spectralBalancer: "oxitone.spectral-balancer",
  busCompressor: "oxitone.bus-compressor",
  warmth: "oxitone.warmth",
  bassEnhancer: "oxitone.bass-enhancer",
  bassContour: "oxitone.bass-contour",
  exciter: "oxitone.exciter",
  tape: "oxitone.tape",
  isolator: "oxitone.isolator",
  pitchShifter: "oxitone.pitch-shifter",
} as const;
