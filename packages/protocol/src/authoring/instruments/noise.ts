import { z } from "zod";
import { envelopeOptionsSchema, lfoShape, range } from "./parameters.js";

export const noiseColors = ["white", "pink", "brown", "blue", "violet", "crackle"] as const;
export type NoiseColor = (typeof noiseColors)[number];

export const noiseOptionsSchema = z.strictObject({
  color: z.enum(noiseColors).optional(),
  density: range(0, 1).optional(),
  width: range(0, 1).optional(),
  seed: range(0, 9999).int().optional(),
  filter: z
    .strictObject({
      type: z.enum(["lowpass", "highpass", "bandpass", "off"]).optional(),
      /** Independent 12 dB/oct high-pass before the main filter. Zero bypasses it. */
      lowCutHz: range(0, 2000).optional(),
      cutoff: range(20, 20_000).optional(),
      resonance: range(0, 1).optional(),
      keyTrack: range(-1, 1).optional(),
    })
    .optional(),
  /** Note-triggered, logarithmic sweep from filter.cutoff. Supplying this object enables it. */
  sweep: z
    .strictObject({
      enabled: z.boolean().optional(),
      toHz: range(20, 20_000).optional(),
      beats: range(1 / 16, 64).optional(),
      /** Positive accelerates, negative decelerates. */
      curve: range(-1, 1).optional(),
      /** +1 fades in, -1 fades out, 0 leaves the amp envelope alone. */
      fade: range(-1, 1).optional(),
    })
    .optional(),
  /** Smooth seeded random movement. Cutoff depth is in semitones. */
  drift: z
    .strictObject({
      rateHz: range(0.01, 4).optional(),
      cutoff: range(0, 48).optional(),
      level: range(0, 1).optional(),
      pan: range(0, 1).optional(),
    })
    .optional(),
  filterEnvelope: envelopeOptionsSchema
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
  amp: envelopeOptionsSchema.optional(),
  voiceMode: z.enum(["poly", "mono", "legato"]).optional(),
  glide: range(0, 2).optional(),
  velocitySensitivity: range(0, 1).optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
});

export type NoiseOptions = z.infer<typeof noiseOptionsSchema>;
