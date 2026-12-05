import { z } from "zod";

const n = (min: number, max: number) => z.number().finite().min(min).max(max).optional();
const e = (max: number) => z.number().int().min(0).max(max).optional();

/** DAW-only passthrough visualizer parameters. Not exported from `@oxitone/core` authoring helpers. */
export const visualizerParameterSchemas = {
  spectrum: z
    .object({
      resolution: e(2),
      channelMode: e(2),
      tiltDb: n(-4.5, 6),
      floorDb: n(-120, -48),
      smoothing: n(0, 1),
      peakHold: e(1),
      freeze: e(1),
    })
    .strict(),
  oscilloscope: z
    .object({
      syncMode: e(2),
      windowMs: n(2, 200),
      windowBeats: n(0.125, 4),
      channelMode: e(2),
      gainDb: n(-18, 24),
      triggerLevel: n(-0.9, 0.9),
      freeze: e(1),
    })
    .strict(),
  vectorscope: z
    .object({
      mode: e(1),
      persistence: n(0, 1),
      gainDb: n(-12, 24),
      freeze: e(1),
    })
    .strict(),
  spectrogram: z
    .object({
      resolution: e(2),
      speed: e(2),
      channelMode: e(2),
      floorDb: n(-108, -36),
      tiltDb: n(-3, 6),
      palette: e(2),
      freeze: e(1),
    })
    .strict(),
  loudness: z
    .object({
      targetLufs: n(-30, -6),
      historySeconds: n(5, 60),
      rangeDb: n(18, 72),
      freeze: e(1),
    })
    .strict(),
} as const;

export const visualizerPluginIds = {
  spectrum: "oxitone.spectrum",
  oscilloscope: "oxitone.oscilloscope",
  vectorscope: "oxitone.vectorscope",
  spectrogram: "oxitone.spectrogram",
  loudness: "oxitone.loudness",
} as const;

const VISUALIZER_ID_SET = new Set<string>(Object.values(visualizerPluginIds));

export type VisualizerKind = keyof typeof visualizerParameterSchemas;
export type VisualizerParameters<K extends VisualizerKind> = z.infer<(typeof visualizerParameterSchemas)[K]>;

export function isVisualizerPluginId(pluginId: string): boolean {
  return VISUALIZER_ID_SET.has(pluginId);
}
