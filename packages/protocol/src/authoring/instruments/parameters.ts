import { z } from "zod";

export const range = (min: number, max: number) => z.number().finite().min(min).max(max);
export const lfoShape = z.enum(["sine", "triangle", "ramp", "square"]);

export const envelopeOptionsSchema = z.strictObject({
  attack: range(0, 8).optional(),
  decay: range(0, 8).optional(),
  sustain: range(0, 1).optional(),
  release: range(0, 8).optional(),
});
export type EnvelopeOptions = z.infer<typeof envelopeOptionsSchema>;
