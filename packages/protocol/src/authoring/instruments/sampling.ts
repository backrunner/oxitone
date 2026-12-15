import { z } from "zod";
import { beatWireSchema } from "../../base/beat.js";
import { entityIdSchema, frameWireSchema } from "../../base/primitives.js";
import { envelopeOptionsSchema, range } from "./parameters.js";

export const samplerOptionsSchema = z.strictObject({
  rootKey: range(0, 127).int().optional(),
  velocitySensitivity: range(0, 1).optional(),
  amp: envelopeOptionsSchema.optional(),
  loop: z.enum(["off", "forward"]).optional(),
  startSeconds: range(0, 600).optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
});
export type SamplerOptions = z.infer<typeof samplerOptionsSchema>;

export const slicePositionSchema = z.union([
  z.strictObject({ frames: frameWireSchema }),
  z.strictObject({ beat: beatWireSchema }),
]);
export const sliceSpecSchema = z.strictObject({
  start: slicePositionSchema,
  end: slicePositionSchema.optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
  rate: range(0.25, 4).optional(),
  reverse: z.boolean().optional(),
});
export const slicerStateSchema = z.strictObject({
  sampleId: entityIdSchema,
  slices: z.union([
    z.array(sliceSpecSchema).min(1).max(64),
    z.strictObject({ grid: range(1, 64).int() }),
    z.strictObject({
      onset: z.strictObject({ algorithm: z.literal("onset-v1"), sensitivity: range(0, 1).optional() }),
    }),
  ]),
  triggerNote: range(0, 127).int().optional(),
  playMode: z.enum(["oneshot", "gate"]),
  tempoSync: z.enum(["off", "repitch"]).optional(),
});
export type SlicerState = z.infer<typeof slicerStateSchema>;
