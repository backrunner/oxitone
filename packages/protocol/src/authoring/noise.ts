import { z } from "zod";

export const noiseColors = ["white", "pink", "brown", "blue", "violet", "crackle"] as const;
export type NoiseColor = (typeof noiseColors)[number];

const range = (min: number, max: number) => z.number().finite().min(min).max(max);
const lfoShape = z.enum(["sine", "triangle", "ramp", "square"]);

const envelopeSchema = z.strictObject({
  attack: range(0, 8).optional(),
  decay: range(0, 8).optional(),
  sustain: range(0, 1).optional(),
  release: range(0, 8).optional(),
});

export const noiseOptionsSchema = z.strictObject({
  color: z.enum(noiseColors).optional(),
  density: range(0, 1).optional(),
  width: range(0, 1).optional(),
  seed: range(0, 9999).int().optional(),
  filter: z
    .strictObject({
      type: z.enum(["lowpass", "highpass", "bandpass"]).optional(),
      cutoff: range(20, 20_000).optional(),
      resonance: range(0, 1).optional(),
      keyTrack: range(-1, 1).optional(),
    })
    .optional(),
  filterEnvelope: envelopeSchema
    .extend({
      amount: range(-72, 72).optional(),
    })
    .optional(),
  lfo: z
    .strictObject({
      shape: lfoShape.optional(),
      rateHz: range(0.01, 30).optional(),
      phase: range(0, 1).optional(),
      cutoff: range(-48, 48).optional(),
      level: range(-1, 1).optional(),
      pan: range(-1, 1).optional(),
    })
    .optional(),
  amp: envelopeSchema.optional(),
  voiceMode: z.enum(["poly", "mono", "legato"]).optional(),
  glide: range(0, 2).optional(),
  velocitySensitivity: range(0, 1).optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
});

export type NoiseOptions = z.infer<typeof noiseOptionsSchema>;
