import { z } from "zod";
import { projectSnapshotSchema } from "./snapshot.js";
import { registerPluginOptionsSchema } from "../plugins/plugin.js";
import { registerOxpOptionsSchema } from "../plugins/oxp.js";
import { registerVst3OptionsSchema } from "../plugins/vst3-registration.js";
import { transportCommandSchema } from "./commands.js";
import { frameWireSchema } from "../base/primitives.js";
import { documentMessageSchema, documentRequestSchema } from "../document/source-daw.js";
import {
  vst3InstanceInventorySchema,
  vst3InstanceRequestSchema,
  vst3InstanceResultSchema,
} from "../plugins/vst3-instance-control.js";

const version = { protocolVersion: z.literal("1.0") };
export const PREVIEW_MAX_FRAME_BYTES = 64 * 1024 * 1024;
export const previewFrameSchema = z.discriminatedUnion("type", [
  z.strictObject({ ...version, type: z.literal("vst3Instances"), snapshotRevision: frameWireSchema }),
  z.strictObject({
    ...version,
    type: z.literal("vst3Control"),
    snapshotRevision: frameWireSchema,
    request: vst3InstanceRequestSchema,
  }),
  z.object({ ...version, type: z.literal("document"), message: documentMessageSchema }),
  z.object({
    ...version,
    type: z.literal("snapshot"),
    snapshot: projectSnapshotSchema,
    assetBaseDir: z.string().min(1),
    plugins: z.array(registerPluginOptionsSchema).default([]),
    oxpPlugins: z.array(registerOxpOptionsSchema).default([]),
    vst3Plugins: z.array(registerVst3OptionsSchema).default([]),
    // Optional UI metadata is validated locally by the viewer; it cannot reject valid music.
    pluginUis: z.unknown().optional(),
    allowPlugins: z.enum(["any", "signed-only"]).optional(),
    loadBuiltins: z.boolean().optional(),
    hash: z.string().regex(/^[a-f0-9]{64}$/),
  }),
  z.object({
    ...version,
    type: z.literal("diagnostic"),
    code: z.string(),
    message: z.string(),
    path: z.string().optional(),
  }),
  z.object({ ...version, type: z.literal("status"), state: z.enum(["building", "watching"]) }),
  z.object({ ...version, type: z.literal("transport"), command: transportCommandSchema }),
  z.object({ ...version, type: z.literal("query") }),
  z.object({ ...version, type: z.literal("shutdown") }),
]);
export type PreviewFrame = z.infer<typeof previewFrameSchema>;
export type PreviewSnapshotFrame = Extract<PreviewFrame, { type: "snapshot" }>;

export const previewResponseSchema = z.discriminatedUnion("type", [
  z.strictObject({
    ...version,
    type: z.literal("vst3Instances"),
    snapshotRevision: frameWireSchema,
    inventory: vst3InstanceInventorySchema,
  }),
  z.strictObject({
    ...version,
    type: z.literal("vst3Control"),
    snapshotRevision: frameWireSchema,
    result: vst3InstanceResultSchema,
  }),
  z.object({
    ...version,
    type: z.literal("state"),
    revision: frameWireSchema.nullable(),
    seenRevision: frameWireSchema.nullable(),
    activeGraphGeneration: frameWireSchema.optional(),
    cursor: frameWireSchema,
    audibleFrame: frameWireSchema,
    playing: z.boolean(),
    xruns: z.number().int().nonnegative(),
    pluginFaults: z.number().int().nonnegative(),
    tracks: z.number().int().nonnegative(),
    patterns: z.number().int().nonnegative(),
    documentProtocolVersion: z.literal("2.0").optional(),
    engineProtocolVersion: z.string().optional(),
    engineVersion: z.string().optional(),
    documentRequests: z.array(documentRequestSchema).max(64).optional(),
  }),
  z.object({
    ...version,
    type: z.literal("rejected"),
    code: z.string(),
    message: z.string(),
    path: z.string().nullable().optional(),
    documentRequests: z.array(documentRequestSchema).max(64).optional(),
  }),
]);
export type PreviewResponse = z.infer<typeof previewResponseSchema>;
