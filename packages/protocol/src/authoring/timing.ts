import { z } from "zod";
import { beatWireSchema } from "../base/beat.js";

/** Accompanies a versioned ProjectSnapshot; evaluated without an engine or assets. */
export const beatDurationQuerySchema = z.object({
  startBeat: beatWireSchema,
  durationSeconds: z.number().finite().nonnegative(),
});
export type BeatDurationQuery = z.infer<typeof beatDurationQuerySchema>;
export const beatDurationResultSchema = z.object({
  protocolVersion: z.string(),
  durationBeats: beatWireSchema,
});

/** Two Project beats to measure on the effective tempo; `endBeat` may equal `startBeat`. */
export const tempoSpanQuerySchema = z.object({
  startBeat: beatWireSchema,
  endBeat: beatWireSchema,
});
export type TempoSpanQuery = z.infer<typeof tempoSpanQuerySchema>;
export const tempoSpanResultSchema = z.object({
  protocolVersion: z.string(),
  startSeconds: z.number().finite().nonnegative(),
  endSeconds: z.number().finite().nonnegative(),
  startBpm: z.number().finite().positive(),
  minBpm: z.number().finite().positive(),
  maxBpm: z.number().finite().positive(),
});
/** Elapsed seconds and tempo range between two Project beats. */
export type TempoSpan = Omit<z.infer<typeof tempoSpanResultSchema>, "protocolVersion">;
