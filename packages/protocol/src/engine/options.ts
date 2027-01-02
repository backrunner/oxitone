import { z } from "zod";
import { beatWireSchema } from "../base/beat.js";
import { entityIdSchema, frameWireSchema, timecodeSchema } from "../base/primitives.js";

export const engineOptionsSchema = z.object({
  sampleRate: z.number().int().positive().optional(),
  blockSize: z.union([z.literal(64), z.literal(128), z.literal(256)]).optional(),
  renderAheadBlocks: z.number().int().min(2).max(16).optional(),
  latencyMode: z.enum(["buffered", "direct"]).optional(),
  allowPlugins: z.enum(["signed-only", "any"]).optional(),
  loadBuiltins: z.boolean().optional(),
  outputDeviceId: z.string().optional(),
  audioBackend: z.enum(["device", "simulated"]).optional(),
  deviceRatePolicy: z.enum(["adapt-device", "resample"]).optional(),
  deviceChangePolicy: z.enum(["follow-default", "pause"]).optional(),
  metronome: z.object({ enabled: z.boolean(), level: z.number().finite().min(0).max(1).optional() }).optional(),
});
export type EngineOptions = z.infer<typeof engineOptionsSchema>;

/** Control-thread asset resolution for native graph compilation. */
export const compileOptionsSchema = z.object({ assetBaseDir: z.string().min(1).optional() });
export type CompileOptions = z.infer<typeof compileOptionsSchema>;

/** Render range boundary: exactly one of bar / beat / timecode / marker. */
export const renderPositionSchema = z.union([
  z.strictObject({ bar: z.number().int().min(1) }),
  z.strictObject({ beat: beatWireSchema }),
  timecodeSchema,
  z.strictObject({ marker: entityIdSchema }),
]);
export type RenderPosition = z.infer<typeof renderPositionSchema>;

export const audioExportFormatSchema = z.enum(["wav", "flac", "mp3", "ogg", "m4a", "aac"]);
export type AudioExportFormat = z.infer<typeof audioExportFormatSchema>;

export const resampleQualitySchema = z.enum(["64-sinc", "256-sinc", "512-sinc"]);
export type ResampleQuality = z.infer<typeof resampleQualitySchema>;

const bitDepthSchema = z.union([z.literal(16), z.literal(24), z.literal("float32")]);
const ditherSchema = z.enum(["tpdf", "none"]);

export const renderFormatTargetSchema = z.object({
  format: audioExportFormatSchema,
  path: z.string().min(1).optional(),
  bitDepth: bitDepthSchema.optional(),
  dither: ditherSchema.optional(),
  bitrateKbps: z.number().int().min(8).max(320).optional(),
  quality: z.number().finite().min(-0.2).max(9).optional(),
  compressionLevel: z.number().int().min(0).max(8).optional(),
});
export type RenderFormatTarget = z.infer<typeof renderFormatTargetSchema>;

/** Where a single-track mixdown takes its signal: ahead of every bus, or through the full mix path. */
export const trackTapSchema = z.enum(["mixer-input", "master"]);
export type TrackTap = z.infer<typeof trackTapSchema>;

/** Render one track alone into a single file. */
export const trackMixdownSchema = z.strictObject({
  id: entityIdSchema,
  /** Defaults to `mixer-input`, which can be placed back on the same bus. */
  tap: trackTapSchema.optional(),
});
export type TrackMixdown = z.infer<typeof trackMixdownSchema>;

export const renderOptionsSchema = z.object({
  path: z.string().min(1),
  /** Keep an existing master or stem directory by publishing the next numbered take. */
  ifExists: z.enum(["replace", "number"]).optional(),
  start: renderPositionSchema.optional(),
  end: renderPositionSchema.optional(),
  sampleRate: z.number().int().positive().optional(),
  blockSize: z.union([z.literal(64), z.literal(128), z.literal(256)]).optional(),
  tailSeconds: z.number().finite().nonnegative().optional(),
  respectSolo: z.boolean().optional(),
  seed: z.number().int().nonnegative().optional(),
  bitDepth: bitDepthSchema.optional(),
  dither: ditherSchema.optional(),
  stems: z.enum(["none", "mixer-channels", "tracks"]).optional(),
  /** Mix down this track only. Cannot be combined with `stems`. */
  track: trackMixdownSchema.optional(),
  includeMetronome: z.boolean().optional(),
  format: audioExportFormatSchema.optional(),
  formats: z.array(renderFormatTargetSchema).min(1).optional(),
  bitrateKbps: z.number().int().min(8).max(320).optional(),
  quality: z.number().finite().min(-0.2).max(9).optional(),
  compressionLevel: z.number().int().min(0).max(8).optional(),
  /** Sample preparation, playback and any encoder rate conversion. Defaults to 256-sinc. */
  resampleQuality: resampleQualitySchema.optional(),
  /** Base directory for resolving relative `SampleRef.assetUri` values during the render. */
  assetBaseDir: z.string().min(1).optional(),
});
export type RenderOptions = z.infer<typeof renderOptionsSchema>;

/** Levels describe the encoder input after sample-rate conversion. Quantization
 * and lossy encoding can change peaks and loudness in the decoded file. */
export const renderFileReportSchema = z.object({
  path: z.string(),
  format: audioExportFormatSchema,
  sampleRate: z.number().int().positive(),
  /** Effective storage and quantization for WAV and FLAC. Float WAV has no dither. */
  bitDepth: bitDepthSchema.optional(),
  dither: ditherSchema.optional(),
  /** FLAC only. For broad playback support, use WAV when this is false. */
  flacStreamableSubset: z.boolean().optional(),
  /** Selected MP3 CBR or AAC long-term average target, excluding container overhead. */
  targetBitrateKbps: z.number().finite().positive().optional(),
  stem: entityIdSchema.optional(),
  durationSeconds: z.number().finite().nonnegative(),
  peakDbfs: z.number().finite(),
  truePeakDbfs: z.number().finite(),
  integratedLufs: z.number().finite(),
});
export type RenderFileReport = z.infer<typeof renderFileReportSchema>;

export const renderReportSchema = z.object({
  files: z.array(renderFileReportSchema),
  graphLatencyFrames: frameWireSchema,
});
export type RenderReport = z.infer<typeof renderReportSchema>;

/** Audio output device descriptor (04-api-contracts.md). Empty until M4 device I/O. */
export const outputDeviceInfoSchema = z.object({
  id: z.string().min(1),
  name: z.string(),
  nominalSampleRates: z.array(z.number().int().positive()),
  bufferFrameSizeRange: z.tuple([z.number().int().positive(), z.number().int().positive()]),
  isDefault: z.boolean(),
});
export type OutputDeviceInfo = z.infer<typeof outputDeviceInfoSchema>;

/** The active output clocks in Hz. All latency frame counts use the project clock. */
export const outputLatencySchema = z.object({
  projectSampleRate: z.number().int().positive(),
  deviceSampleRate: z.number().finite().min(1),
  frames: frameWireSchema,
  seconds: z.number().finite().nonnegative(),
  breakdown: z.object({
    ring: frameWireSchema,
    resampler: frameWireSchema,
    /** Maximum active callback length converted to project frames. */
    deviceBuffer: frameWireSchema,
    safetyOffset: frameWireSchema,
    deviceLatency: frameWireSchema,
  }),
});
export type OutputLatency = z.infer<typeof outputLatencySchema>;

/** One structured diagnostic event from the realtime engine. */
export const engineDiagnosticEventSchema = z.object({
  code: z.string().min(1),
  severity: z.enum(["warning", "error"]),
  frame: frameWireSchema,
  message: z.string(),
});
export type EngineDiagnosticEvent = z.infer<typeof engineDiagnosticEventSchema>;

/**
 * Realtime counters and drained events (05-performance-and-benchmarks.md
 * §诊断). Event delivery is destructive: each call returns the events
 * raised since the previous call.
 */
export const engineDiagnosticsSchema = z.object({
  state: z.enum(["stopped", "playing", "paused", "rendering"]),
  cursor: frameWireSchema,
  blocks: z.number().int().nonnegative(),
  deadlineMisses: z.number().int().nonnegative(),
  /** Buffered output pulls with fewer audio frames than the device requested. */
  xruns: z.number().int().nonnegative(),
  nanBlocks: z.number().int().nonnegative(),
  queueDrops: z.number().int().nonnegative(),
  performanceWarnings: z.number().int().nonnegative(),
  engineLoad: z.number().finite().nonnegative(),
  /** Occupancy sampled after a worker write, in device-rate frames. */
  ringOccupancyFrames: z.number().int().nonnegative(),
  blockTimeNs: z.object({
    p50: z.number().int().nonnegative(),
    p95: z.number().int().nonnegative(),
    p99: z.number().int().nonnegative(),
    max: z.number().int().nonnegative(),
  }),
  events: z.array(engineDiagnosticEventSchema),
});
export type EngineDiagnostics = z.infer<typeof engineDiagnosticsSchema>;

export const MIDI_DEFAULT_PPQ = 960;
export const MIDI_MAX_PPQ = 0x7fff;

export const midiExportOptionsSchema = z.object({
  path: z.string().min(1).optional(),
  ppq: z.number().int().min(1).max(MIDI_MAX_PPQ).optional(),
  tempoEventResolutionTicks: z.number().int().min(1).optional(),
});
export type MidiExportOptions = z.infer<typeof midiExportOptionsSchema>;

export const midiChannelAssignmentSchema = z.object({
  trackId: entityIdSchema,
  channel: z.number().int().min(1).max(16),
  source: z.enum(["explicit", "auto"]),
});
export type MidiChannelAssignment = z.infer<typeof midiChannelAssignmentSchema>;

export const midiSkippedAutomationSchema = z.object({
  laneId: entityIdSchema,
  targetEntityId: entityIdSchema,
  targetParameterId: z.string(),
  reason: z.string(),
});
export type MidiSkippedAutomation = z.infer<typeof midiSkippedAutomationSchema>;

export const midiDiagnosticsSchema = z.object({
  ppq: z.number().int().min(1).max(MIDI_MAX_PPQ),
  tempoEventResolutionTicks: z.number().int().min(1),
  tempoEventCount: z.number().int().nonnegative(),
  noteTrackCount: z.number().int().nonnegative(),
  channelAssignments: z.array(midiChannelAssignmentSchema),
  skippedAutomation: z.array(midiSkippedAutomationSchema),
});
export type MidiDiagnostics = z.infer<typeof midiDiagnosticsSchema>;

/** `path`/`bytes` are present when the export wrote a file, `bytesBase64` otherwise. */
export const midiExportReportSchema = z.object({
  path: z.string().optional(),
  bytes: z.number().int().nonnegative().optional(),
  bytesBase64: z.string().optional(),
  diagnostics: midiDiagnosticsSchema,
});
export type MidiExportReport = z.infer<typeof midiExportReportSchema>;
