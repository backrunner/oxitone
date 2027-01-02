import { z } from "zod";
import { sampleRefSchema } from "../authoring/refs.js";

/** Replace a track with its own mixdown. `sample` must be a `mixer-input` mixdown of the whole project. */
export const trackBounceSchema = z.strictObject({
  /** Builder-order address of the track; no execution IDs are written into authored source. */
  track: z.number().int().nonnegative(),
  sample: sampleRefSchema.omit({ id: true }).strict(),
});
export type TrackBounce = z.infer<typeof trackBounceSchema>;
