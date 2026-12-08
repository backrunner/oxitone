import { z } from "zod";
import { automationRangeEditSchema } from "../authoring/automation-edit.js";
import { noteEditSchema, sourceNoteSchema } from "../authoring/pattern-source.js";
import { effectRefSchema, instrumentRefSchema } from "../authoring/refs.js";
import { projectStructureEditSchemas } from "./project-edit-structure.js";

const index = z.number().int().nonnegative();
const mix = z
  .object({
    level: z.number().finite().min(0).max(2).optional(),
    pan: z.number().finite().min(-1).max(1).optional(),
    mute: z.boolean().optional(),
    solo: z.boolean().optional(),
  })
  .strict();
const parameterValues = z.record(z.string().min(1).max(256), z.number().finite());
const effectHostValues = z
  .object({
    mix: z.number().finite().min(0).max(1).optional(),
    bypass: z.boolean().optional(),
  })
  .strict();
/** Source-level operations address builder order; execution IDs never enter authored code. */
export const projectEditSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("channel"), index, values: mix }).strict(),
  z.object({ kind: z.literal("bus"), index, values: mix }).strict(),
  z
    .object({
      kind: z.literal("track"),
      index,
      enabled: z.boolean().optional(),
      mute: z.boolean().optional(),
      solo: z.boolean().optional(),
    })
    .strict()
    .refine(
      (edit) => edit.enabled !== undefined || edit.mute !== undefined || edit.solo !== undefined,
      "track edit is empty",
    ),
  z.object({ kind: z.literal("tempo"), bpm: z.number().finite().min(20).max(999) }).strict(),
  z
    .object({
      kind: z.literal("effectOrder"),
      owner: z.enum(["channel", "bus"]),
      index,
      order: z.array(index).max(256),
    })
    .strict(),
  z
    .object({ kind: z.literal("instrument"), index, config: instrumentRefSchema.omit({ instanceId: true }).strict() })
    .strict(),
  z
    .object({
      kind: z.literal("effect"),
      owner: z.enum(["channel", "bus"]),
      index,
      slot: index.optional(),
      config: effectRefSchema.omit({ instanceId: true }).strict().optional(),
    })
    .strict(),
  z
    .object({
      kind: z.literal("pluginParameters"),
      owner: z.enum(["channel", "bus"]),
      index,
      slot: index.optional(),
      parameters: parameterValues.optional(),
      replaceParameters: z.boolean().optional(),
      host: effectHostValues.optional(),
      state: z.unknown().optional(),
    })
    .strict()
    .refine(
      (edit) => edit.parameters !== undefined || edit.host !== undefined || edit.state !== undefined,
      "pluginParameters edit requires parameters, host values, or state",
    )
    .refine(
      (edit) => !(edit.owner === "bus" && edit.slot === undefined),
      "bus pluginParameters edits require an effect slot",
    )
    .refine(
      (edit) => !(edit.owner === "channel" && edit.slot === undefined && edit.host !== undefined),
      "instrument pluginParameters edits do not accept effect host settings",
    ),
  z
    .object({
      kind: z.literal("patternNotes"),
      index,
      clip: index.optional(),
      operations: z.array(noteEditSchema).max(100_000),
      lengthBeats: z.number().finite().positive().optional(),
    })
    .strict(),
  z
    .object({
      kind: z.literal("patternLiteral"),
      index,
      clip: index.optional(),
      lengthBeats: z.number().finite().positive(),
      name: z.string().max(256).optional(),
      notes: z.array(sourceNoteSchema).max(100_000),
    })
    .strict(),
  z
    .object({
      kind: z.literal("automationRange"),
      index,
      clip: index.optional(),
      edit: automationRangeEditSchema,
    })
    .strict(),
  ...projectStructureEditSchemas,
]);
export type ProjectEdit = z.infer<typeof projectEditSchema>;
