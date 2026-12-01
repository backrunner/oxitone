import { z } from "zod";
import { sampleRefSchema } from "../authoring/refs.js";
import { generatorClipRefSchema } from "../plugins/generator.js";

export const generatedSampleDescriptorSchema = sampleRefSchema.omit({ id: true }).strict();
export type GeneratedSampleDescriptor = z.infer<typeof generatedSampleDescriptorSchema>;

export const generatedStemPlacementSchema = z.strictObject({
  name: z.string().min(1).max(256),
  sample: generatedSampleDescriptorSchema,
  gain: z.number().finite().min(0).max(2).optional(),
  pan: z.number().finite().min(-1).max(1).optional(),
});
export type GeneratedStemPlacement = z.infer<typeof generatedStemPlacementSchema>;

/** Deterministic placement of single or multi-stem generated audio without execution IDs. */
export const generatedAudioImportSchema = z.discriminatedUnion("kind", [
  z.strictObject({
    kind: z.literal("audioTake"),
    name: z.string().min(1).max(256).optional(),
    track: z.number().int().min(0).optional(),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000).optional(),
    tempoSync: z.enum(["off", "stretch", "repitch"]),
    sample: generatedSampleDescriptorSchema,
  }),
  z.strictObject({
    kind: z.literal("audioStems"),
    startBeat: z.number().finite().min(0).max(1_000_000_000),
    durationBeats: z.number().finite().positive().max(1_000_000_000).optional(),
    tempoSync: z.enum(["off", "stretch", "repitch"]),
    muteSourceClip: generatorClipRefSchema.optional(),
    stems: z.array(generatedStemPlacementSchema).min(1).max(32),
  }),
]);
export type GeneratedAudioImport = z.infer<typeof generatedAudioImportSchema>;
