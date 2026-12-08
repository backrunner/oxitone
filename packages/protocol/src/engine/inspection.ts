import { z } from "zod";
import { entityIdSchema, frameWireSchema } from "../base/primitives.js";
import { renderPositionSchema } from "./options.js";
import { beatWireSchema } from "../base/beat.js";

export const audioTapSchema = z.discriminatedUnion("stage", [
  z.strictObject({ stage: z.literal("master") }),
  z.strictObject({
    stage: z.literal("instrument"),
    channelId: entityIdSchema,
    port: z.number().int().nonnegative().optional(),
  }),
  z.strictObject({ stage: z.literal("clip"), clipId: entityIdSchema }),
  z.strictObject({ stage: z.literal("postInserts"), channelId: entityIdSchema }),
  z.strictObject({ stage: z.literal("postFader"), channelId: entityIdSchema }),
  z.strictObject({ stage: z.literal("bus"), busId: entityIdSchema }),
  z.strictObject({ stage: z.literal("masterSend"), busId: entityIdSchema }),
]);
export type AudioTap = z.infer<typeof audioTapSchema>;
const tracks = z.array(entityIdSchema).nonempty();
const probeNotes = z
  .array(
    z.strictObject({
      pitch: z.number().int().min(0).max(127),
      velocity: z.number().positive().max(1),
    }),
  )
  .min(1)
  .max(128);
export const inspectionSelectionSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("mix") }),
  z.strictObject({ kind: z.literal("audition"), trackIds: tracks }),
  z.strictObject({ kind: z.literal("compareWithout"), trackIds: tracks }),
  z.strictObject({ kind: z.literal("compareBypass"), instanceId: entityIdSchema }),
  z.strictObject({ kind: z.literal("probe"), channelId: entityIdSchema, notes: probeNotes.optional() }),
]);
export const inspectAudioOptionsSchema = z.strictObject({
  path: z.string().min(1),
  assetBaseDir: z.string().min(1).optional(),
  start: renderPositionSchema.optional(),
  end: renderPositionSchema.optional(),
  tailSeconds: z.number().finite().nonnegative().optional(),
  selection: inspectionSelectionSchema.optional(),
  taps: z.array(audioTapSchema).min(1).max(32).optional(),
  includeAudio: z.boolean().optional(),
});
export type InspectAudioOptions = z.infer<typeof inspectAudioOptionsSchema>;
const db = z.number().finite().nullable();
const inspectionSignalSchema = z.object({
  tap: z.union([audioTapSchema, z.object({ stage: z.enum(["withoutTracks", "bypassed", "difference"]) })]),
  name: z.string(),
  signalIndex: z.number().int().nonnegative(),
  latencyFrames: frameWireSchema,
  digitalSilence: z.boolean(),
  pcmSha256: z.string().length(64),
  rmsDbfs: db,
  peakDbfs: db,
  truePeakDbfs: db,
  integratedLufs: db,
  midRmsDbfs: db,
  sideRmsDbfs: db,
  spectrum: z.string().nullable(),
  audio: z.string().nullable(),
});
export const audioInspectionSchema = z.object({
  formatVersion: z.literal(1),
  directory: z.string(),
  report: z.string(),
  analysis: z.literal("analysis.json").optional(),
  overview: z.string(),
  observations: z.string(),
  catalog: z.string(),
  events: z.string(),
  measurements: z.string(),
  projectId: entityIdSchema,
  revision: frameWireSchema,
  snapshotSha256: z.string().length(64),
  sampleRate: z.number().int().positive(),
  blockSize: z.number().int().positive(),
  seed: z.number().int(),
  startFrame: frameWireSchema,
  endFrame: frameWireSchema,
  contentEndFrame: frameWireSchema,
  graphLatencyFrames: frameWireSchema,
  selection: inspectionSelectionSchema,
  baselineRepeat: z.object({ identical: z.boolean(), peakDifferenceDbfs: db, rmsDifferenceDbfs: db }).nullable(),
  noteOnCount: z.number().int().nonnegative(),
  markers: z.array(
    z.object({ id: entityIdSchema, name: z.string().nullable(), beat: beatWireSchema, frame: frameWireSchema }),
  ),
  regions: z.array(
    z.object({
      bar: z.number().int().positive(),
      startFrame: frameWireSchema,
      endFrame: frameWireSchema,
      startBeat: beatWireSchema,
      bpm: z.number().positive(),
      timeSignature: z.tuple([z.number().int(), z.number().int()]),
    }),
  ),
  signals: z.array(inspectionSignalSchema),
});
export type AudioInspection = z.infer<typeof audioInspectionSchema>;
