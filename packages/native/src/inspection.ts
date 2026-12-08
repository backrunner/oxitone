import {
  audioAnalysisSchema,
  audioInspectionSchema,
  inspectAudioOptionsSchema,
  ErrorCode,
  OxitoneError,
  type AudioAnalysis,
  type AudioInspection,
  type InspectAudioOptions,
  type ProjectSnapshot,
} from "@oxitone/protocol";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { call } from "./call.js";
import { encodeRequestSnapshot, parseRequest } from "./request.js";
import type { EngineHandle } from "./index.js";

/** Inspect an offline performance. Artifact paths are relative to the returned directory. */
export function inspectAudio(
  engine: EngineHandle,
  snapshot: ProjectSnapshot | string,
  options: InspectAudioOptions,
): AudioInspection {
  const request = parseRequest(inspectAudioOptionsSchema, options, "inspection.options");
  const json = encodeRequestSnapshot(snapshot);
  const response = call((binding) => binding.inspectAudio(engine.id, json, JSON.stringify(request)));
  return audioInspectionSchema.parse(JSON.parse(response));
}

/** Read a published inspection or a standalone copy of its analysis.json, without an engine. */
export async function readAudioAnalysis(input: AudioInspection | string): Promise<AudioAnalysis> {
  const path = typeof input === "string" ? input : input.analysis && join(input.directory, input.analysis);
  if (path === undefined)
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      "This inspection predates standalone analysis. Render it again to capture its numeric spectrum.",
    );
  let contents: string;
  try {
    contents = await readFile(path, "utf8");
  } catch (cause) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Cannot read audio analysis", { cause, details: { path } });
  }
  let data;
  try {
    data = JSON.parse(contents);
  } catch (cause) {
    throw new OxitoneError(ErrorCode.InvalidProject, "Invalid audio analysis JSON", { cause, details: { path } });
  }
  if (data?.format === "oxitone.audio-analysis" && typeof data.formatVersion === "number" && data.formatVersion !== 1)
    throw new OxitoneError(ErrorCode.ProtocolVersionUnsupported, "Unsupported audio analysis version", {
      details: { path },
    });
  return parseRequest(audioAnalysisSchema, data, "analysis");
}
