import {
  inspectSampleRequestSchema,
  sampleInfoSchema,
  cacheSampleRequestSchema,
  cachedSampleInfoSchema,
  encodeOggVorbisRequestSchema,
  encodedAudioInfoSchema,
  PROTOCOL_VERSION,
  type SampleInfo,
  type CachedSampleInfo,
  type EncodedAudioInfo,
  ErrorCode,
  OxitoneError,
  checkProtocolVersion,
} from "@oxitone/protocol";
import { call } from "./call.js";
import { requestFrame } from "./request.js";

/** Synchronous control-thread decode for metadata; never opens an audio device. */
export function inspectSample(path: string): SampleInfo {
  const request = inspectSampleRequestSchema.safeParse({ protocolVersion: PROTOCOL_VERSION, path });
  if (!request.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, "invalid sample path", { details: { path: "path" } });
  }
  const response = call((binding) => binding.inspectSample(JSON.stringify(request.data)));
  const info = sampleInfoSchema.parse(JSON.parse(response));
  checkProtocolVersion(info.protocolVersion);
  return info;
}

/** Decode and atomically publish an immutable float32 WAV on the control thread. */
export function cacheSample(path: string, cacheDir: string): CachedSampleInfo {
  const request = cacheSampleRequestSchema.safeParse({ protocolVersion: PROTOCOL_VERSION, path, cacheDir });
  if (!request.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, "invalid sample cache request", {
      details: { path: String(request.error.issues[0]?.path[0] ?? "path") },
    });
  }
  const response = call((binding) => binding.cacheSample(JSON.stringify(request.data)));
  const info = cachedSampleInfoSchema.parse(JSON.parse(response));
  checkProtocolVersion(info.protocolVersion);
  return info;
}

/** Where and how `encodeOggVorbis` writes; frames count from the input's first frame. */
export interface EncodeOggVorbisOptions {
  /** Any file the sample importer decodes (WAV, AIFF, FLAC, MP3, MP4/M4A, Ogg). */
  path: string;
  output: string;
  /** Vorbis VBR quality, -0.2..1 (default 0.4). */
  quality?: number;
  startFrame?: bigint | number;
  frames?: bigint | number;
}

/**
 * Encode a file, or a frame range of it, to Ogg Vorbis (aoTuV libvorbis,
 * quality VBR) and publish it atomically. Control thread; no PCM crosses
 * into JavaScript; the same input gives the same bytes.
 */
export function encodeOggVorbis(options: EncodeOggVorbisOptions): EncodedAudioInfo {
  const request = encodeOggVorbisRequestSchema.safeParse({
    protocolVersion: PROTOCOL_VERSION,
    path: options.path,
    output: options.output,
    quality: options.quality,
    startFrame: requestFrame(options.startFrame, "startFrame"),
    frames: requestFrame(options.frames, "frames"),
  });
  if (!request.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, "invalid ogg vorbis export request", {
      details: { path: String(request.error.issues[0]?.path[0] ?? "path") },
    });
  }
  const response = call((binding) => binding.encodeOggVorbis(JSON.stringify(request.data)));
  const info = encodedAudioInfoSchema.parse(JSON.parse(response));
  checkProtocolVersion(info.protocolVersion);
  return info;
}
