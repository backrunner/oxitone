import { z } from "zod";
import { instrumentRefSchema, sampleEditSpecSchema, sampleRefSchema } from "../authoring/refs.js";
import {
  automationClipSpecSchema,
  automationLaneSpecSchema,
  insertRoutingSchema,
  sendSpecSchema,
} from "../authoring/specs.js";
import { loopSpecSchema, tempoSegmentSchema, timeSignatureSegmentSchema } from "../authoring/timeline.js";
import { entityIdSchema as id, frameWireSchema as frame } from "../base/primitives.js";
import { audioInspectionSchema } from "./inspection.js";

const name = z.string().nullable();
const inserts = z.array(
  z.object({
    instanceId: id.nullable(),
    pluginId: z.string(),
    version: z.string(),
    bypass: z.boolean(),
    mix: z.number(),
    parameters: instrumentRefSchema.shape.parameters,
  }),
);

/** The authoring identities and effective routing accompanying a rendered observation. */
export const inspectionCatalogSchema = z.object({
  formatVersion: z.literal(1),
  clock: z.string(),
  eventSource: z.string(),
  markers: audioInspectionSchema.shape.markers,
  authoredTempoMap: z.array(tempoSegmentSchema),
  timeSignatureMap: z.array(timeSignatureSegmentSchema),
  tracks: z.array(
    z.object({
      id,
      name,
      channelIds: z.array(id),
      enabled: z.boolean(),
      mute: z.boolean(),
      tempo: z.number().nullable(),
    }),
  ),
  channels: z.array(
    z.object({
      id,
      name,
      instrument: z.string(),
      version: z.string(),
      instanceId: id.nullable(),
      parameters: instrumentRefSchema.shape.parameters,
      resources: z.record(z.string(), z.string()).nullable(),
      level: z.number(),
      pan: z.number(),
      mute: z.boolean(),
      mixerChannelId: id,
      trackIds: z.array(id),
      outputRoutes: z.record(z.string(), id).nullable(),
      midiRoutes: z.record(id, z.array(id)).nullable(),
      inserts,
    }),
  ),
  buses: z.array(
    z.object({
      id,
      name,
      level: z.number(),
      balance: z.number(),
      mute: z.boolean(),
      masterSendRatio: z.number().nullable(),
      sends: z.array(sendSpecSchema),
      insertRoutes: z.record(id, insertRoutingSchema).nullable(),
      inserts,
    }),
  ),
  sampleClips: z.array(
    z.object({
      id,
      trackId: id,
      sampleId: id,
      startFrame: frame,
      endFrame: frame,
      enabled: z.boolean(),
      tempoSync: z.enum(["off", "stretch", "repitch"]),
      loop: loopSpecSchema.nullable(),
      rate: z.number(),
      gain: z.number(),
      pan: z.number(),
    }),
  ),
  samples: z.array(
    sampleRefSchema
      .pick({ id: true, sha256: true, frames: true, sampleRate: true, channels: true })
      .extend({ edits: sampleEditSpecSchema.nullable() }),
  ),
  automation: z.array(automationLaneSpecSchema),
  automationClips: z.array(automationClipSpecSchema).nullable(),
  hostParameterEvents: z.array(
    z.object({
      entityId: id,
      parameterId: z.string(),
      value: z.number(),
      atFrame: frame.nullable(),
    }),
  ),
});
