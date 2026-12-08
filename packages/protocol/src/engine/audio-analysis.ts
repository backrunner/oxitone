import { z } from "zod";
import { entityIdSchema, frameWireSchema, pitchSchema } from "../base/primitives.js";
import { inspectionCatalogSchema } from "./inspection-catalog.js";
import { audioInspectionSchema } from "./inspection.js";

const db = z.number().nullable();
const bandPeaks = z.array(db).length(6);
const columnLevels = z.array(db).min(1).max(512);
const event = z.object({
  frame: frameWireSchema,
  trackId: entityIdSchema,
  channelId: entityIdSchema,
  pitch: pitchSchema,
  velocity: z.number().min(0).max(1),
});
const noteEvent = z.discriminatedUnion("kind", [
  event.extend({ kind: z.enum(["noteOn", "noteOff"]), scheduledFrameBeforeSwing: frameWireSchema }),
  event.extend({ kind: z.literal("heldAtStart"), onFrame: frameWireSchema }),
]);
const signal = audioInspectionSchema.shape.signals.element.extend({
  regions: z
    .array(z.object({ rmsDbfs: db, peakDbfs: db, midRmsDbfs: db, sideRmsDbfs: db }))
    .min(1)
    .max(64),
  columnRmsDbfs: columnLevels,
  bandPeaksDbfs: bandPeaks.nullable(),
  columnBandPeaksDbfs: z.array(bandPeaks).min(1).max(512).nullable(),
  spectrogramDbfs: z.array(z.array(db).length(80)).min(1).max(512).nullable(),
});

/** Portable, self-contained measurements and scheduled notes from one offline inspection. */
export const audioAnalysisSchema = audioInspectionSchema
  .omit({
    directory: true,
    report: true,
    analysis: true,
    overview: true,
    observations: true,
    measurements: true,
    markers: true,
  })
  .extend({
    format: z.literal("oxitone.audio-analysis"),
    projectName: z.string().nullable(),
    catalog: inspectionCatalogSchema,
    columnEdgesFrames: z.array(frameWireSchema).min(2).max(513),
    spectrum: z.object({
      windows: z.tuple([z.number().int().positive(), z.number().int().positive()]),
      crossoverHz: z.number().positive(),
      hopFrames: z.number().int().positive(),
      bands: z.literal(80),
      frequencyScale: z.literal("log"),
      rangeHz: z.tuple([z.number(), z.number()]),
      displayDbfs: z.tuple([z.number(), z.number()]),
      bandPeakBoundariesHz: z.array(z.number()).length(5),
      bandCentersHz: z.array(z.number().positive()).length(80),
      matrixAxes: z.tuple([z.literal("timeColumn"), z.literal("frequencyBand")]),
      resolutionDb: z.literal(0.1),
      method: z.string(),
    }),
    trackActivity: z.array(
      z.object({
        trackId: entityIdSchema,
        noteOnCount: z.number().int().nonnegative(),
        columns: z.array(z.number().int().min(0).max(255)).min(1).max(512),
      }),
    ),
    events: z.array(noteEvent),
    signals: z.array(signal).min(1),
  })
  .superRefine((report, ctx) => {
    const columns = report.columnEdgesFrames.length - 1;
    const fail = (path: (string | number)[], message: string) => ctx.addIssue({ code: "custom", path, message });
    if (columns > 0) {
      const start = BigInt(report.startFrame);
      const length = BigInt(report.endFrame) - start;
      const count = BigInt(columns);
      const expectedEdge = (i: number) => (start + (BigInt(i) * length + count - 1n) / count).toString();
      if (length < count || report.columnEdgesFrames.some((edge, i) => edge !== expectedEdge(i)))
        fail(["columnEdgesFrames"], "Column edges must partition the reported frame interval");
    }
    report.trackActivity.forEach((track, i) => {
      if (track.columns.length !== columns) fail(["trackActivity", i, "columns"], "Expected one value per time column");
    });
    report.signals.forEach((s, i) => {
      if (s.signalIndex !== i) fail(["signals", i, "signalIndex"], "Expected signal index in capture order");
      if (s.regions.length !== report.regions.length) fail(["signals", i, "regions"], "Expected one value per region");
      if (s.columnRmsDbfs.length !== columns)
        fail(["signals", i, "columnRmsDbfs"], "Expected one value per time column");
      const captured = s.spectrum !== null;
      if ((s.bandPeaksDbfs !== null) !== captured)
        fail(["signals", i, "bandPeaksDbfs"], "Inconsistent spectrum capture");
      for (const key of ["columnBandPeaksDbfs", "spectrogramDbfs"] as const) {
        if (captured ? s[key]?.length !== columns : s[key] !== null)
          fail(["signals", i, key], "Expected one row per captured time column");
      }
    });
  });

export type AudioAnalysis = z.infer<typeof audioAnalysisSchema>;
