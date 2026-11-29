import { z } from "zod";

const index = z.number().int().min(0);
const identity = { pluginId: z.string().min(1).max(512), pluginVersion: z.string().min(1).max(256) };
/** An effect insert in builder order, checked against the plugin it must still contain. */
export const insertAutomationTargetSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("channelInsert"), index, slot: index, ...identity }),
  z.strictObject({ kind: z.literal("busInsert"), index, slot: index, ...identity }),
]);
/** "Create automation clip" on a control: a flat Playlist override clip on a new Track. */
export const parameterAutomationEditSchema = z.strictObject({
  target: insertAutomationTargetSchema,
  scope: z.literal("effectHost"),
  parameter: z.literal("mix"),
  /** Normalized value of the flat curve; insert mix is already 0..1. */
  value: z.number().finite().min(0).max(1),
  startBeat: z.number().finite().min(0),
  durationBeats: z.number().finite().positive(),
  trackName: z.string().trim().min(1).max(256),
});
export type InsertAutomationTarget = z.infer<typeof insertAutomationTargetSchema>;
export type ParameterAutomationEdit = z.infer<typeof parameterAutomationEditSchema>;
