import { z } from "zod";
import { envelopeOptionsSchema, lfoShape, range } from "./parameters.js";

export const additiveOptionsSchema = z.strictObject({
  partials: range(1, 64).int().optional(),
  rolloff: range(0, 2).optional(),
  evenOdd: range(-1, 1).optional(),
  fundamental: range(0, 2).optional(),
  stretch: range(-0.5, 1).optional(),
  phaseSpread: range(0, 1).optional(),
  formant: z
    .strictObject({
      center: range(80, 12_000).optional(),
      width: range(0.1, 1).optional(),
      depth: range(-1, 1).optional(),
    })
    .optional(),
  comb: range(0, 1).optional(),
  harmonicDecay: range(0, 1).optional(),
  shimmer: range(0, 1).optional(),
  spread: range(0, 1).optional(),
  modEnvelope: envelopeOptionsSchema
    .extend({
      rolloff: range(-1, 1).optional(),
      formant: range(-48, 48).optional(),
    })
    .optional(),
  lfo: z
    .strictObject({
      shape: lfoShape.optional(),
      rateHz: range(0.01, 30).optional(),
      phase: range(0, 1).optional(),
      pitch: range(-12, 12).optional(),
      formant: range(-36, 36).optional(),
      evenOdd: range(-1, 1).optional(),
    })
    .optional(),
  amp: envelopeOptionsSchema.optional(),
  voiceMode: z.enum(["poly", "mono", "legato"]).optional(),
  glide: range(0, 2).optional(),
  velocitySensitivity: range(0, 1).optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
});

export type AdditiveOptions = z.infer<typeof additiveOptionsSchema>;
