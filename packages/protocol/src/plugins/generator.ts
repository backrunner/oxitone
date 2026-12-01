import { z } from "zod";
import { sourceNoteSchema } from "../authoring/pattern-source.js";

const id = z.string().min(1).max(128);
const handle = z.string().min(1).max(256);

export const generatorFieldSchema = z.strictObject({
  id,
  kind: z.enum(["text", "textarea", "number", "toggle", "select"]),
  label: z.string().min(1).max(128),
  required: z.boolean().optional(),
  defaultText: z.string().max(4096).optional(),
  defaultNumber: z.number().finite().optional(),
  defaultToggle: z.boolean().optional(),
  min: z.number().finite().optional(),
  max: z.number().finite().optional(),
  options: z.array(z.string().min(1).max(128)).min(1).max(64).optional(),
});
export type GeneratorField = z.infer<typeof generatorFieldSchema>;

export const generatorActionKindSchema = z.enum(["generateAudio", "transformAudio", "generatePattern"]);
export type GeneratorActionKind = z.infer<typeof generatorActionKindSchema>;

export const generatorActionSchema = z.strictObject({
  id,
  title: z.string().min(1).max(128),
  kind: generatorActionKindSchema,
  description: z.string().max(512).optional(),
  acceptsSelection: z.boolean().optional(),
  acceptsReferenceAudio: z.boolean().optional(),
  fields: z.array(generatorFieldSchema).max(32),
});
export type GeneratorAction = z.infer<typeof generatorActionSchema>;

export const mcpPollingSpecSchema = z.strictObject({
  statusTool: id,
  taskIdField: id.optional(),
  statusArgField: id.optional(),
  statusField: id.optional(),
  completedValues: z.array(z.string().min(1).max(64)).min(1).max(16).optional(),
  failedValues: z.array(z.string().min(1).max(64)).min(1).max(16).optional(),
  intervalMs: z.number().int().min(50).max(30_000).optional(),
  maxAttempts: z.number().int().min(1).max(600).optional(),
});
export type McpPollingSpec = z.infer<typeof mcpPollingSpecSchema>;

export const mcpTransportSpecSchema = z.discriminatedUnion("kind", [
  z.strictObject({
    kind: z.literal("http"),
    url: z.string().url().max(2048),
    bearerTokenEnv: z
      .string()
      .regex(/^[A-Z_][A-Z0-9_]{0,127}$/)
      .optional(),
    headers: z.record(id, z.string().max(2048)).optional(),
  }),
  z.strictObject({
    kind: z.literal("stdio"),
    command: z.string().min(1).max(1024),
    args: z.array(z.string().max(1024)).max(64).optional(),
  }),
]);
export type McpTransportSpec = z.infer<typeof mcpTransportSpecSchema>;

export const mcpServerRegistrationSchema = z.strictObject({
  generatorId: id,
  version: z.string().min(1).max(64).optional(),
  displayName: z.string().min(1).max(128),
  vendor: z.string().max(128).optional(),
  transport: mcpTransportSpecSchema,
  polling: mcpPollingSpecSchema.optional(),
  actions: z.array(generatorActionSchema).max(64).optional(),
});
export type McpServerRegistration = z.infer<typeof mcpServerRegistrationSchema>;

export const generatorManifestEntrySchema = z.discriminatedUnion("kind", [
  z.strictObject({
    kind: z.literal("mcp"),
    generatorId: id,
    version: z.string().min(1).max(64),
    displayName: z.string().min(1).max(128),
    vendor: z.string().max(128),
    license: z.string().max(128).optional(),
    transport: mcpTransportSpecSchema,
    polling: mcpPollingSpecSchema.optional(),
    actions: z.array(generatorActionSchema).max(64).optional(),
  }),
  z.strictObject({
    kind: z.literal("module"),
    generatorId: id,
    version: z.string().min(1).max(64),
    displayName: z.string().min(1).max(128),
    vendor: z.string().max(128),
    license: z.string().max(128).optional(),
    entry: z.string().min(1).max(512),
    actions: z.array(generatorActionSchema).min(1).max(64),
  }),
]);
export type GeneratorManifestEntry = z.infer<typeof generatorManifestEntrySchema>;

export const generatorInstallManifestSchema = z.strictObject({
  formatVersion: z.literal(1),
  generators: z.array(generatorManifestEntrySchema).max(256),
});
export type GeneratorInstallManifest = z.infer<typeof generatorInstallManifestSchema>;

export const generatorCatalogEntrySchema = z.strictObject({
  handle,
  generatorId: id,
  version: z.string().min(1).max(64),
  displayName: z.string().min(1).max(128),
  vendor: z.string().max(128),
  scope: z.enum(["user", "package"]),
  transportKind: z.enum(["http", "stdio", "module"]),
  endpointLabel: z.string().max(512),
  status: z.enum(["ready", "uninspected", "invalid"]),
  diagnostic: z.string().max(2048).optional(),
  actions: z.array(generatorActionSchema).max(64),
});
export type GeneratorCatalogEntry = z.infer<typeof generatorCatalogEntrySchema>;

export const generatorClipRefSchema = z.strictObject({
  sample: z.number().int().min(0),
  clip: z.number().int().min(0),
});
export type GeneratorClipRef = z.infer<typeof generatorClipRefSchema>;

export const generatorJobViewSchema = z.strictObject({
  id: handle,
  generator: handle,
  generatorName: z.string().min(1).max(128),
  actionId: id,
  actionKind: generatorActionKindSchema,
  status: z.enum(["running", "completed", "failed"]),
  progress: z.string().max(512).optional(),
  track: z.number().int().min(0).optional(),
  startBeat: z.number().finite().min(0).max(1_000_000_000),
  durationBeats: z.number().finite().positive().max(1_000_000_000),
  error: z.strictObject({ code: z.string(), message: z.string() }).optional(),
});
export type GeneratorJobView = z.infer<typeof generatorJobViewSchema>;

export const generatorStemFileSchema = z.strictObject({
  name: z.string().min(1).max(256),
  path: z.string().min(1).max(4096),
});
export type GeneratorStemFile = z.infer<typeof generatorStemFileSchema>;

export const generatorArtifactSchema = z.discriminatedUnion("kind", [
  z.strictObject({
    kind: z.literal("audioTake"),
    id: handle,
    jobId: handle,
    generatorName: z.string().min(1).max(128),
    label: z.string().min(1).max(256),
    path: z.string().min(1).max(4096),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000),
    track: z.number().int().min(0).optional(),
  }),
  z.strictObject({
    kind: z.literal("audioStems"),
    id: handle,
    jobId: handle,
    generatorName: z.string().min(1).max(128),
    label: z.string().min(1).max(256),
    stems: z.array(generatorStemFileSchema).min(1).max(32),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000),
    sourceClip: generatorClipRefSchema.optional(),
  }),
  z.strictObject({
    kind: z.literal("pattern"),
    id: handle,
    jobId: handle,
    generatorName: z.string().min(1).max(128),
    label: z.string().min(1).max(256),
    lengthBeats: z.number().finite().positive().max(1_000_000_000),
    notes: z.array(sourceNoteSchema).min(1).max(16_384),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000),
    track: z.number().int().min(0).optional(),
  }),
]);
export type GeneratorArtifact = z.infer<typeof generatorArtifactSchema>;

export const generatorFitModeSchema = z.enum(["stretch", "repitch", "off"]);
export type GeneratorFitMode = z.infer<typeof generatorFitModeSchema>;

export const generatorFieldValueSchema = z.union([z.string().max(16_384), z.number().finite(), z.boolean()]);
export type GeneratorFieldValue = z.infer<typeof generatorFieldValueSchema>;

export const generatorCommandSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("refresh") }),
  z.strictObject({ kind: z.literal("inspect"), generator: handle }),
  z.strictObject({ kind: z.literal("addMcp"), server: mcpServerRegistrationSchema }),
  z.strictObject({ kind: z.literal("removeMcp"), generator: handle }),
  z.strictObject({
    kind: z.literal("run"),
    generator: handle,
    actionId: id,
    values: z.record(id, generatorFieldValueSchema),
    track: z.number().int().min(0).optional(),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000),
    referenceAudio: z.boolean().optional(),
    sourceClip: generatorClipRefSchema.optional(),
  }),
  z.strictObject({ kind: z.literal("cancel"), jobId: handle }),
  z.strictObject({
    kind: z.literal("commit"),
    artifactId: handle,
    track: z.number().int().min(0).optional(),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000).optional(),
    fitMode: generatorFitModeSchema,
    muteSourceClip: z.boolean().optional(),
  }),
  z.strictObject({ kind: z.literal("discard"), artifactId: handle }),
]);
export type GeneratorCommand = z.infer<typeof generatorCommandSchema>;
