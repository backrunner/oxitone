import { z } from "zod";
import { masteringEffectParameterSchemas, masteringEffectPluginIds } from "./mastering-effects.js";

const n = (min: number, max: number) => z.number().finite().min(min).max(max).optional();
const e = (max: number) => z.number().int().min(0).max(max).optional();
/** Physical values. Host mix/bypass remain outside the DSP parameter table. */
export const effectParameterSchemas = {
  eq: z
    .object({
      "band1.freqHz": n(20, 20000),
      "band1.gainDb": n(-24, 24),
      "band2.freqHz": n(20, 20000),
      "band2.q": n(0.1, 18),
      "band2.gainDb": n(-24, 24),
      "band3.freqHz": n(20, 20000),
      "band3.q": n(0.1, 18),
      "band3.gainDb": n(-24, 24),
      "band4.freqHz": n(20, 20000),
      "band4.gainDb": n(-24, 24),
    })
    .strict(),
  clipper: z.object({ mode: e(1), driveDb: n(0, 36), outputDb: n(-24, 12) }).strict(),
  filter: z.object({ mode: e(4), slope: e(1), cutoffHz: n(20, 20000), resonance: n(0.1, 24) }).strict(),
  phaser: z
    .object({
      rateHz: n(0.05, 10),
      depth: n(0, 1),
      centerHz: n(100, 8000),
      feedback: n(0, 0.9),
      stages: e(1),
    })
    .strict(),
  chorus: z
    .object({
      rateHz: n(0.05, 8),
      depth: n(0, 1),
      delayMs: n(5, 30),
      feedback: n(-0.85, 0.85),
      width: n(0, 2),
      voices: e(1),
      highpassHz: n(20, 1000),
      lowpassHz: n(1000, 20000),
    })
    .strict(),
  saturator: z.object({ curve: e(1), oversample: e(1), driveDb: n(0, 36), outputDb: n(-24, 12) }).strict(),
  utility: z.object({ gainDb: n(-24, 24), width: n(0, 2), mono: e(1), polarity: e(1) }).strict(),
  distortion: z
    .object({
      mode: e(3),
      driveDb: n(0, 36),
      outputDb: n(-36, 12),
      toneHz: n(200, 20000),
      bias: n(-1, 1),
    })
    .strict(),
  multiband: z
    .object({
      depth: n(0, 1),
      upwardDb: n(0, 24),
      downwardRatio: n(1, 20),
      upperThresholdDb: n(-36, 0),
      lowerThresholdDb: n(-60, -24),
      attackMs: n(0.1, 100),
      releaseMs: n(10, 1000),
      lowHz: n(60, 500),
      highHz: n(1000, 8000),
      lowGainDb: n(-18, 18),
      midGainDb: n(-18, 18),
      highGainDb: n(-18, 18),
      outputDb: n(-24, 12),
    })
    .strict(),
  compressor: z
    .object({
      thresholdDb: n(-60, 0),
      ratio: n(1, 40),
      attackMs: n(0.1, 200),
      releaseMs: n(10, 2000),
      kneeDb: n(0, 24),
      makeupDb: n(0, 24),
      detector: e(1),
      sidechainHighpassHz: n(20, 2000),
      rateBeats: n(0.0625, 16),
      rateSeconds: n(0.02, 10),
      lfoDepth: n(0, 1),
      lfoShape: e(3),
      lfoPhase: n(0, 1),
    })
    .strict(),
  gate: z
    .object({
      thresholdDb: n(-80, 0),
      attackMs: n(0.01, 100),
      holdMs: n(0, 500),
      releaseMs: n(1, 2000),
      hysteresisDb: n(0, 24),
      rangeDb: n(-120, 0),
      sidechainHpHz: n(20, 4000),
      sidechainLpHz: n(500, 20000),
      flip: e(1),
      listen: e(1),
    })
    .strict(),
  delay: z
    .object({
      timeBeats: n(0.03125, 8),
      timeSeconds: n(0.001, 10),
      feedback: n(0, 0.95),
      feedbackFilterHz: n(100, 18000),
      pingPong: e(1),
      highpassHz: n(20, 2000),
      ducking: n(0, 1),
      stereoOffset: n(-0.25, 0.25),
      saturation: n(0, 1),
      modRateHz: n(0.05, 6),
      modDepth: n(0, 1),
    })
    .strict(),
  reverb: z
    .object({
      decaySeconds: n(0.1, 12),
      damping: n(0, 1),
      predelayMs: n(0, 100),
      highpassHz: n(20, 2000),
      lowpassHz: n(1000, 20000),
      ducking: n(0, 1),
      width: n(0, 2),
    })
    .strict(),
  nonlinearFilter: z
    .object({ mode: e(3), cutoffHz: n(20, 20000), resonance: n(0, 1), driveDb: n(0, 30), outputDb: n(-30, 12) })
    .strict(),
  compactor: z
    .object({
      thresholdDb: n(-60, 0),
      upwardDb: n(0, 24),
      attackMs: n(0.1, 100),
      releaseMs: n(10, 1000),
      transient: n(-1, 1),
      outputDb: n(-24, 12),
    })
    .strict(),
  multibandDynamics: z
    .object({
      depth: n(0, 1),
      time: n(0.1, 10),
      upwardDb: n(0, 36),
      downwardRatio: n(1, 40),
      lowHz: n(60, 500),
      highHz: n(1000, 8000),
      lowGainDb: n(-18, 18),
      midGainDb: n(-18, 18),
      highGainDb: n(-18, 18),
      outputDb: n(-24, 12),
    })
    .strict(),
  resonator: z
    .object({
      frequencyHz: n(20, 4000),
      decaySeconds: n(0.02, 8),
      spread: n(0, 1),
      brightness: n(0, 1),
      inharmonicity: n(0, 1),
      outputDb: n(-36, 12),
    })
    .strict(),
  frequencyShifter: z.object({ shiftHz: n(-5000, 5000), stereoHz: n(-100, 100), outputDb: n(-24, 12) }).strict(),
  flanger: z
    .object({ rateHz: n(0.01, 10), delayMs: n(0.2, 10), depthMs: n(0, 10), feedback: n(-0.95, 0.95), stereo: n(0, 1) })
    .strict(),
  convolver: z
    .object({ predelayMs: n(0, 200), highpassHz: n(20, 2000), lowpassHz: n(1000, 20000), outputDb: n(-36, 12) })
    .strict(),
  bitcrush: z
    .object({
      bits: n(2, 24),
      rateHz: n(200, 48000),
      jitter: n(0, 1),
      outputDb: n(-24, 12),
      driveDb: n(0, 24),
      mode: e(1),
      lowpassHz: n(500, 20000),
    })
    .strict(),
  spreader: z.object({ width: n(0, 2), amount: n(0, 1), bassMonoHz: n(20, 1000) }).strict(),
  limiter: z
    .object({
      ceilingDb: n(-12, 0),
      releaseMs: n(5, 1000),
      inputDb: n(-12, 24),
      sidechainGainDb: n(-24, 36),
      sidechainHighpassHz: n(20, 2000),
      rateBeats: n(0.0625, 16),
      rateSeconds: n(0.02, 10),
      lfoDepth: n(0, 1),
      lfoShape: e(3),
      lfoPhase: n(0, 1),
    })
    .strict(),
  transientShaper: z
    .object({
      attackDb: n(-24, 24),
      sustainDb: n(-24, 24),
      attackMs: n(0.2, 50),
      releaseMs: n(10, 1000),
      detectorHz: n(20, 12000),
      clip: e(1),
      outputDb: n(-24, 12),
    })
    .strict(),
  maximizer: z
    .object({
      thresholdDb: n(-36, 0),
      ceilingDb: n(-12, 0),
      character: n(0, 1),
      releaseMs: n(5, 1000),
      stereoLink: n(0, 1),
    })
    .strict(),
  balance: z
    .object({
      balance: n(-1, 1),
      pan: n(-1, 1),
      width: n(0, 2),
      gainDb: n(-24, 24),
      channelMode: e(4),
      invertLeft: e(1),
      invertRight: e(1),
      phaseAmount: n(-1, 1),
      phaseHz: n(20, 10000),
    })
    .strict(),
  deEsser: z
    .object({
      frequencyHz: n(1000, 16000),
      q: n(0.5, 8),
      thresholdDb: n(-48, 0),
      maxReductionDb: n(0, 24),
      releaseMs: n(5, 300),
      mode: e(1),
      listen: e(1),
    })
    .strict(),
  autoPan: z
    .object({
      rateBeats: n(0.0625, 16),
      rateSeconds: n(0.02, 10),
      depth: n(0, 1),
      stereoPhase: n(0, 1),
      shape: e(3),
      bassBypassHz: n(20, 500),
      outputDb: n(-24, 12),
    })
    .strict(),
  ...masteringEffectParameterSchemas,
} as const;

export const effectPluginIds = {
  eq: "oxitone.eq",
  clipper: "oxitone.clipper",
  filter: "oxitone.filter",
  phaser: "oxitone.phaser",
  chorus: "oxitone.chorus",
  saturator: "oxitone.saturator",
  utility: "oxitone.utility",
  distortion: "oxitone.distortion",
  multiband: "oxitone.multiband",
  compressor: "oxitone.compressor",
  gate: "oxitone.gate",
  delay: "oxitone.delay",
  reverb: "oxitone.reverb",
  nonlinearFilter: "oxitone.nonlinear-filter",
  compactor: "oxitone.compactor",
  multibandDynamics: "oxitone.multiband-dynamics",
  resonator: "oxitone.resonator",
  frequencyShifter: "oxitone.frequency-shifter",
  flanger: "oxitone.flanger",
  convolver: "oxitone.convolver",
  bitcrush: "oxitone.bitcrush",
  spreader: "oxitone.spreader",
  limiter: "oxitone.limiter",
  transientShaper: "oxitone.transient-shaper",
  maximizer: "oxitone.maximizer",
  balance: "oxitone.balance",
  deEsser: "oxitone.de-esser",
  autoPan: "oxitone.auto-pan",
  ...masteringEffectPluginIds,
} as const;
export type EffectKind = keyof typeof effectParameterSchemas;
export type EffectParameters<K extends EffectKind> = z.infer<(typeof effectParameterSchemas)[K]>;
