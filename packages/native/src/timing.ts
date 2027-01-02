import {
  beatDurationQuerySchema,
  beatDurationResultSchema,
  beatToWire,
  checkProtocolVersion,
  ErrorCode,
  OxitoneError,
  tempoSpanQuerySchema,
  tempoSpanResultSchema,
  type ProjectSnapshot,
  type TempoSpan,
} from "@oxitone/protocol";
import { call } from "./call.js";
import { encodeRequestSnapshot } from "./request.js";

/** Synchronous duration conversion through Rust's effective tempo map; no engine needed. */
export function resolveBeatDuration(snapshot: ProjectSnapshot, startBeat: number, durationSeconds: number): number {
  const query = beatDurationQuerySchema.safeParse({ startBeat: beatToWire(startBeat), durationSeconds });
  if (!query.success)
    throw new OxitoneError(ErrorCode.InvalidProject, "invalid timing query", { details: { path: "durationSeconds" } });
  const result = beatDurationResultSchema.parse(
    JSON.parse(
      call((binding) => binding.resolveBeatDuration(encodeRequestSnapshot(snapshot), JSON.stringify(query.data))),
    ),
  );
  checkProtocolVersion(result.protocolVersion);
  return result.durationBeats.numerator / result.durationBeats.denominator;
}

/** Elapsed seconds and tempo range between two beats on Rust's effective tempo map; no engine needed. */
export function resolveTempoSpan(snapshot: ProjectSnapshot, startBeat: number, endBeat: number): TempoSpan {
  const query = tempoSpanQuerySchema.safeParse({ startBeat: beatToWire(startBeat), endBeat: beatToWire(endBeat) });
  if (!query.success)
    throw new OxitoneError(ErrorCode.InvalidProject, "invalid tempo span query", { details: { path: "endBeat" } });
  const { protocolVersion, ...span } = tempoSpanResultSchema.parse(
    JSON.parse(
      call((binding) => binding.resolveTempoSpan(encodeRequestSnapshot(snapshot), JSON.stringify(query.data))),
    ),
  );
  checkProtocolVersion(protocolVersion);
  return span;
}
