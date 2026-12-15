import { z } from "zod";

export const modulationSources = [
  "off",
  "lfo1",
  "lfo2",
  "ampEnv",
  "filterEnv",
  "modEnv",
  "velocity",
  "keytrack",
  "noteRandom",
  "macro1",
  "macro2",
  "macro3",
  "macro4",
  "lfo3",
  "lfo4",
  "pressure",
  "slide",
  "bend",
] as const;
export const modulationTargets = [
  "pitch",
  "cutoff",
  "positionA",
  "positionB",
  "warpA",
  "warpB",
  "fm",
  "ring",
  "mix",
  "pan",
  "level",
  "positionC",
  "warpC",
  "levelA",
  "levelB",
  "levelC",
  "noiseLevel",
  "subLevel",
  "resonance",
  "cutoff2",
  "resonance2",
  "pitchA",
  "pitchB",
  "pitchC",
  "warp2A",
  "warp2B",
  "warp2C",
] as const;

/** Equally spaced bipolar knots. A loop interpolates back to the first knot. */
export const drawnLfoSchema = z.strictObject({
  points: z.array(z.number().min(-1).max(1)).min(2).max(16),
  beats: z
    .number()
    .min(1 / 16)
    .max(32)
    .optional(),
  interpolation: z.enum(["smooth", "linear"]).optional(),
  mode: z.enum(["loop", "oneShot"]).optional(),
});
export const modulationRouteSchema = z.strictObject({
  source: z.enum(modulationSources),
  target: z.enum(modulationTargets),
  amount: z.number().finite().min(-1).max(1),
  curve: z.number().finite().min(-1).max(1).optional(),
});
export const curvedEnvelopeSchema = z.strictObject({
  attack: z.number().finite().min(0).max(8).optional(),
  decay: z.number().finite().min(0).max(8).optional(),
  sustain: z.number().finite().min(0).max(1).optional(),
  release: z.number().finite().min(0).max(8).optional(),
  attackCurve: z.number().finite().min(-1).max(1).optional(),
  decayCurve: z.number().finite().min(-1).max(1).optional(),
  releaseCurve: z.number().finite().min(-1).max(1).optional(),
});
