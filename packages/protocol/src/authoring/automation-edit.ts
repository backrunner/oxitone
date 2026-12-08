import { z } from "zod";
import { curveSchema } from "./curve.js";

/** Source-local curve range replacement payload shared by Document and Project.configure edits. */
export const automationRangeEditSchema = z.object({
  start: z.number().finite().nonnegative(),
  end: z.number().finite().positive(),
  fadeBeats: z.number().finite().nonnegative().optional(),
  points: z
    .array(
      z.object({
        beat: z.number().finite().nonnegative(),
        value: z.number().finite().min(0).max(1),
        curve: curveSchema.optional(),
      }),
    )
    .min(1)
    .max(4096),
});

export type AutomationRangeEdit = z.infer<typeof automationRangeEditSchema>;
