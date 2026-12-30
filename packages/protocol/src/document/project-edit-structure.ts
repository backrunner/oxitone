import { z } from "zod";
import { PATTERN_SOURCE_LIMITS, sourceNoteSchema } from "../authoring/pattern-source.js";
import { instrumentRefSchema } from "../authoring/refs.js";

const index = z.number().int().nonnegative();
const label = z.string().min(1).max(256);

/** Structural, routing, timeline and clip-property ProjectEdit schemas. */
export const projectStructureEditSchemas = [
  z
    .object({
      kind: z.literal("createPattern"),
      /** Also create a named track, its default instrument and the first placement at beat zero. */
      placeOnNewTrack: label.optional(),
      lengthBeats: z.number().finite().positive(),
      name: label.optional(),
      notes: z.array(sourceNoteSchema).max(PATTERN_SOURCE_LIMITS.events).optional(),
    })
    .strict(),
  z
    .object({
      kind: z.literal("createTrack"),
      name: label.optional(),
      channels: z.array(index).max(256).optional(),
      tempo: z.number().finite().min(20).max(999).optional(),
    })
    .strict(),
  z.object({ kind: z.literal("renameTrack"), index, name: label.nullable() }).strict(),
  z.object({ kind: z.literal("removeTrack"), index }).strict(),
  z.object({ kind: z.literal("trackChannels"), index, channels: z.array(index).max(256) }).strict(),
  z
    .object({
      kind: z.literal("trackTempo"),
      index,
      bpm: z.number().finite().min(20).max(999).nullable(),
    })
    .strict(),
  z
    .object({
      kind: z.literal("createChannel"),
      name: label.optional(),
      mixerChannelIndex: index.optional(),
      instrument: instrumentRefSchema.omit({ instanceId: true }).strict().optional(),
    })
    .strict(),
  z.object({ kind: z.literal("renameChannel"), index, name: label.nullable() }).strict(),
  z.object({ kind: z.literal("removeChannel"), index }).strict(),
  z
    .object({
      kind: z.literal("channelRoute"),
      index,
      mixerChannelIndex: index.optional(),
      swing: z.number().finite().min(0).max(1).optional(),
    })
    .strict()
    .refine(
      (edit) => edit.mixerChannelIndex !== undefined || edit.swing !== undefined,
      "channelRoute edit requires mixerChannelIndex or swing",
    ),
  z.object({ kind: z.literal("createBus"), name: label.optional() }).strict(),
  z.object({ kind: z.literal("renameBus"), index, name: label.nullable() }).strict(),
  z.object({ kind: z.literal("removeBus"), index }).strict(),
  z
    .object({
      kind: z.literal("busSend"),
      index,
      destinationIndex: index,
      ratio: z.number().finite().min(0).max(1),
      preFader: z.boolean().optional(),
      sidechain: z.boolean().optional(),
    })
    .strict(),
  z.object({ kind: z.literal("removeBusSend"), index, destinationIndex: index }).strict(),
  z.object({ kind: z.literal("busMasterSend"), index, ratio: z.number().finite().min(0).max(1) }).strict(),
  z
    .object({
      kind: z.literal("tempoMap"),
      segments: z
        .array(
          z
            .object({
              startBeat: z.number().finite().min(0),
              bpm: z.number().finite().min(20).max(999),
              curve: z.enum(["step", "linear", "exponential"]).optional(),
            })
            .strict(),
        )
        .min(1)
        .max(4096),
    })
    .strict(),
  z
    .object({
      kind: z.literal("timeSignatureMap"),
      segments: z
        .array(
          z
            .object({
              startBar: z.number().int().min(1),
              numerator: z.number().int().min(1),
              denominator: z.number().int().min(1),
            })
            .strict(),
        )
        .min(1)
        .max(4096),
    })
    .strict(),
  z
    .object({
      kind: z.literal("markers"),
      markers: z
        .array(
          z
            .object({
              name: z.string().max(256).optional(),
              startBeat: z.number().finite().min(0),
            })
            .strict(),
        )
        .max(4096),
    })
    .strict(),
  z
    .object({
      kind: z.literal("patternClip"),
      clip: index,
      transpose: z.number().int().min(-60).max(60).optional(),
      velocityScale: z.number().finite().min(0).max(2).optional(),
      probability: z.number().finite().min(0).max(1).optional(),
      sourceSeed: z.number().int().min(0).max(0xffffffff).optional(),
      sourceOffsetBeats: z.number().finite().nonnegative().optional(),
      loopCount: z.number().int().min(1).nullable().optional(),
      lastBeat: z.number().finite().positive().nullable().optional(),
    })
    .strict()
    .refine(
      (edit) =>
        edit.transpose !== undefined ||
        edit.velocityScale !== undefined ||
        edit.probability !== undefined ||
        edit.sourceSeed !== undefined ||
        edit.sourceOffsetBeats !== undefined ||
        edit.loopCount !== undefined ||
        edit.lastBeat !== undefined,
      "patternClip edit is empty",
    )
    .refine(
      (edit) =>
        !(
          edit.loopCount !== undefined &&
          edit.loopCount !== null &&
          edit.lastBeat !== undefined &&
          edit.lastBeat !== null
        ),
      "patternClip loopCount and lastBeat are mutually exclusive",
    ),
  z
    .object({
      kind: z.literal("sampleClip"),
      clip: index,
      gain: z.number().finite().min(0).max(4).optional(),
      pan: z.number().finite().min(-1).max(1).optional(),
      rate: z.number().finite().min(0.125).max(8).optional(),
      tempoSync: z.enum(["off", "stretch", "repitch"]).optional(),
      sourceOffsetBeats: z.number().finite().nonnegative().optional(),
    })
    .strict()
    .refine(
      (edit) =>
        edit.gain !== undefined ||
        edit.pan !== undefined ||
        edit.rate !== undefined ||
        edit.tempoSync !== undefined ||
        edit.sourceOffsetBeats !== undefined,
      "sampleClip edit is empty",
    ),
] as const;
