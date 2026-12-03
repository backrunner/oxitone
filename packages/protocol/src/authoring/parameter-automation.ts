import { z } from "zod";

const index = z.number().int().min(0);
const identity = { pluginId: z.string().min(1).max(512), pluginVersion: z.string().min(1).max(256) };
/** Any instrument or effect insert target in builder order, checked against its plugin identity. */
export const parameterAutomationTargetSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("instrument"), index, ...identity }),
  z.strictObject({ kind: z.literal("channelInsert"), index, slot: index, ...identity }),
  z.strictObject({ kind: z.literal("busInsert"), index, slot: index, ...identity }),
]);
/** "Create automation clip" on any plugin/instrument/host control: a flat Playlist override clip on a new Track. */
export const parameterAutomationEditSchema = z
  .strictObject({
    target: parameterAutomationTargetSchema,
    scope: z.enum(["plugin", "effectHost"]),
    parameter: z.string().min(1).max(256),
    /** Normalized 0..1 initial value of the flat curve (maps through ParameterSpec in Rust). */
    value: z.number().finite().min(0).max(1),
    /** Optional initial curve interpolation ("step" for binary/discrete enum parameters). */
    interpolation: z.enum(["linear", "smooth", "step"]).optional(),
    startBeat: z.number().finite().min(0),
    durationBeats: z.number().finite().positive(),
    trackName: z.string().trim().min(1).max(256),
  })
  .superRefine((edit, ctx) => {
    if (edit.scope === "effectHost") {
      if (edit.target.kind === "instrument") {
        ctx.addIssue({
          code: "custom",
          path: ["scope"],
          message: "instruments do not expose effectHost parameters",
        });
      }
      if (edit.parameter !== "mix" && edit.parameter !== "bypass") {
        ctx.addIssue({
          code: "custom",
          path: ["parameter"],
          message: "effectHost automation supports only 'mix' and 'bypass'",
        });
      }
    }
  });
export type ParameterAutomationTarget = z.infer<typeof parameterAutomationTargetSchema>;
export type ParameterAutomationEdit = z.infer<typeof parameterAutomationEditSchema>;
