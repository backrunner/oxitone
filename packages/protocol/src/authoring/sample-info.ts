import { z } from "zod";
import { frameWireSchema } from "../base/primitives.js";
import { sampleRefSchema } from "./refs.js";
import { sampleProvenanceSchema } from "./sample-provenance.js";

/** Control-thread inspection request; no engine or project is required. */
export const inspectSampleRequestSchema = z.object({
  protocolVersion: z.string(),
  path: z
    .string()
    .min(1)
    .refine((path) => !path.includes("\0"), "path must not contain NUL"),
});
export type InspectSampleRequest = z.infer<typeof inspectSampleRequestSchema>;

/** Decoded dimensions plus original-file provenance; never contains PCM. */
export const sampleInfoSchema = sampleRefSchema
  .pick({
    sha256: true,
    format: true,
    sampleRate: true,
    channels: true,
    frames: true,
  })
  .extend({
    protocolVersion: z.string(),
    sourceChannels: z.number().int().min(1).max(255),
    sourceBitDepth: z.number().int().positive().optional(),
    decoder: z.string().min(1),
    channelLayoutAction: z.enum(["kept", "downmixed-to-stereo"]),
  });
export type SampleInfo = z.infer<typeof sampleInfoSchema>;

/** Explicit import-time WAV cache publication; independent of any engine. */
export const cacheSampleRequestSchema = inspectSampleRequestSchema.extend({
  cacheDir: inspectSampleRequestSchema.shape.path,
});
export type CacheSampleRequest = z.infer<typeof cacheSampleRequestSchema>;

export const cachedSampleInfoSchema = sampleInfoSchema
  .pick({
    protocolVersion: true,
    sha256: true,
    sampleRate: true,
    channels: true,
    frames: true,
  })
  .extend({
    path: inspectSampleRequestSchema.shape.path,
    format: z.literal("wav"),
    provenance: sampleProvenanceSchema,
  });
export type CachedSampleInfo = z.infer<typeof cachedSampleInfoSchema>;

/**
 * Explicit Ogg Vorbis export of a decodable file, or of a frame range of it
 * (`startFrame` and `frames`, decimal strings). Quality is Vorbis VBR,
 * -0.2..1 (default 0.4). Independent of any engine; no PCM crosses into JS.
 */
export const encodeOggVorbisRequestSchema = inspectSampleRequestSchema.extend({
  output: inspectSampleRequestSchema.shape.path,
  quality: z.number().finite().min(-0.2).max(1).optional(),
  startFrame: frameWireSchema.optional(),
  frames: frameWireSchema.optional(),
});
export type EncodeOggVorbisRequest = z.infer<typeof encodeOggVorbisRequestSchema>;

export const encodedAudioInfoSchema = sampleInfoSchema
  .pick({
    protocolVersion: true,
    sha256: true,
    sampleRate: true,
    channels: true,
    frames: true,
  })
  .extend({
    path: inspectSampleRequestSchema.shape.path,
    format: z.literal("ogg"),
    encoder: z.string().min(1),
  });
export type EncodedAudioInfo = z.infer<typeof encodedAudioInfoSchema>;
