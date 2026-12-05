import { z } from "zod";

const index = z.number().int().min(0);
const identity = { pluginId: z.string().min(1).max(512), pluginVersion: z.string().min(1).max(256) };
/** Any instrument, effect insert, or project tempo target. */
export const parameterAutomationTargetSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("instrument"), index, ...identity }),
  z.strictObject({ kind: z.literal("channelInsert"), index, slot: index, ...identity }),
  z.strictObject({ kind: z.literal("busInsert"), index, slot: index, ...identity }),
  z.strictObject({ kind: z.literal("project") }),
]);
/** "Create automation clip" on any plugin/instrument/host control or project tempo: a flat Playlist override clip on a new Track. */
export const parameterAutomationEditSchema = z
  .strictObject({
    target: parameterAutomationTargetSchema,
    scope: z.enum(["plugin", "effectHost", "project"]),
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
    if (edit.scope === "project" && edit.target.kind !== "project") {
      ctx.addIssue({
        code: "custom",
        path: ["scope"],
        message: "project scope requires target.kind === 'project'",
      });
    }
    if (edit.target.kind === "project") {
      if (edit.scope !== "project") {
        ctx.addIssue({
          code: "custom",
          path: ["scope"],
          message: "project automation requires scope === 'project'",
        });
      }
      if (edit.parameter !== "tempo") {
        ctx.addIssue({
          code: "custom",
          path: ["parameter"],
          message: "project automation supports only 'tempo'",
        });
      }
    }
    if (edit.scope === "effectHost") {
      if (edit.target.kind === "instrument" || edit.target.kind === "project") {
        ctx.addIssue({
          code: "custom",
          path: ["scope"],
          message: "instruments and project targets do not expose effectHost parameters",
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
