import { z } from "zod";
import { parameterSpecSchema } from "../authoring/parameter.js";
import { pluginHostFields, pluginVersionSchema, validHostInterval } from "./host-version.js";

/** Named prepared resource slot declared by an ABI 1.0 plugin. */
export const pluginResourceSlotSchema = z.object({
  id: z.string().min(1),
  kind: z.enum(["samplePcm", "opaqueBytes"]),
  required: z.boolean(),
});
export type PluginResourceSlot = z.infer<typeof pluginResourceSlotSchema>;

/** Safe ASCII plugin identifier (no path separators or traversal sequences). */
export const pluginIdSchema = z
  .string()
  .min(1)
  .max(128)
  .regex(/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/, "pluginId must use ASCII alphanumerics, '.', '_', or '-'")
  .refine((value) => !value.includes(".."), "pluginId cannot contain '..'");

/** Expected metadata supplied by a plugin manifest (ABI 1.0 / OXP 1.0). */
export const pluginManifestSchema = z
  .object({
    pluginId: pluginIdSchema,
    pluginVersion: pluginVersionSchema,
    abiMajor: z.literal(1),
    abiMinor: z.number().int().nonnegative(),
    ...pluginHostFields,
    kind: z.enum(["instrument", "effect"]),
    inputLayout: z.enum(["none", "mono", "stereo"]),
    outputLayout: z.enum(["mono", "stereo"]),
    parameters: z.array(parameterSpecSchema).max(4096),
    sidechainInput: z.boolean(),
    reportsTail: z.boolean(),
    supportsState: z.boolean().optional(),
    supportsResources: z.boolean().optional(),
    configMigrate: z.boolean().optional(),
    dynamicResources: z.boolean().optional(),
    audioPassthrough: z.boolean().optional(),
    audioTap: z.boolean().optional(),
    uiOnlyParams: z.boolean().optional(),
    transportAware: z.boolean().optional(),
    midiInput: z.boolean().optional(),
    midiOutput: z.boolean().optional(),
    preferIsolation: z.boolean().optional(),
    initialParamsInCreate: z.boolean().optional(),
    stateSchema: z.string().min(1).optional(),
    resources: z.array(pluginResourceSlotSchema).max(32).optional(),
    maxPolyphony: z.number().int().positive().max(65536).optional(),
  })
  .refine(validHostInterval, "maxHostVersionExclusive must exceed minHostVersion");
export type PluginManifest = z.infer<typeof pluginManifestSchema>;

export const registerPluginOptionsSchema = z.object({
  libraryPath: z.string().min(1),
  expectedHash: z
    .string()
    .regex(/^[a-fA-F0-9]{64}$/)
    .optional(),
  manifest: pluginManifestSchema,
});
export type RegisterPluginOptions = z.infer<typeof registerPluginOptionsSchema>;

export const registeredPluginSchema = z.object({
  pluginId: z.string(),
  pluginVersion: z.string(),
  sha256: z.string().regex(/^[a-f0-9]{64}$/),
});
export type RegisteredPlugin = z.infer<typeof registeredPluginSchema>;

export const pluginDiagnosticsSchema = z.object({
  pluginId: z.string(),
  pluginVersion: z.string(),
  faults: z.number().int().nonnegative(),
});
export type PluginDiagnostics = z.infer<typeof pluginDiagnosticsSchema>;

export const pluginInfoSchema = z.object({
  protocolVersion: z.string(),
  pluginId: z.string(),
  pluginVersion: z.string(),
  abiMajor: z.literal(1).nullable(),
  format: z.enum(["builtin", "oxi", "oxp", "vst3"]),
  kind: z.enum(["instrument", "effect"]),
  parameters: z.array(parameterSpecSchema),
  stateSchema: z.string().nullable(),
});
export type PluginInfo = z.infer<typeof pluginInfoSchema>;
