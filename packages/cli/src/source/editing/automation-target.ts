import { beatFromWire, beatToWire, ErrorCode, OxitoneError, type AutomationRangeEdit } from "@oxitone/protocol";
import type { EvaluatedAutomationSite, ProjectEvaluation } from "../eval/project-evaluation.js";
import { fallbackAutomationLane } from "./project-fallback-writers.js";

const canonicalBeat = (beat: number) => beatFromWire(beatToWire(beat));

/** The protocol's clip edit is in Playlist beats. Points remain relative to the range start. */
export function automationTarget(
  before: ProjectEvaluation,
  site: EvaluatedAutomationSite | undefined,
  rawHandle: string | undefined,
  edit: AutomationRangeEdit,
  lane?: string,
  clipId?: string,
):
  | { site: EvaluatedAutomationSite; edit: AutomationRangeEdit }
  | { index: number; clip?: number; edit: AutomationRangeEdit } {
  const fallback = fallbackAutomationLane(rawHandle);
  const lanes = site?.lanes ?? (fallback ? [fallback] : []);
  if (!lanes.length) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation source is no longer present");
  if (lane !== undefined && (site?.scope === "definition" || lanes.length !== 1 || lanes[0] !== lane)) {
    throw new OxitoneError(ErrorCode.EditScopeConflict, "source boundary does not isolate this lane");
  }
  const snapshot = before.frame.snapshot;
  const clips = snapshot.automationClips ?? [];
  const clip = clipId === undefined ? undefined : clips.find((item) => item.id === clipId);
  if (clipId !== undefined && (!clip || !lanes.includes(clip.laneId)))
    throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip is not part of this source site");
  const laneId = clip?.laneId ?? lanes[0]!;
  const index = before.arrangementOrder.automation.indexOf(laneId);
  const target = snapshot.automation.find((item) => item.id === laneId);
  if (index < 0 || !target) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation lane missing");
  let sourceEdit = edit;
  if (clip) {
    const at = beatFromWire(clip.startBeat);
    const duration = clip.durationBeats ? beatFromWire(clip.durationBeats) : 0;
    if (canonicalBeat(edit.start) < at || canonicalBeat(edit.end) > canonicalBeat(at + duration))
      throw new OxitoneError(ErrorCode.EditScopeConflict, "automation edit falls outside the selected clip");
    const offset = clip.sourceOffsetBeats ? beatFromWire(clip.sourceOffsetBeats) : 0;
    const start = canonicalBeat(offset + (canonicalBeat(edit.start) - at));
    const end = canonicalBeat(offset + (canonicalBeat(edit.end) - at));
    const loop = target.loop;
    const loopEnd = loop
      ? (loop.startBeat ? beatFromWire(loop.startBeat) : 0) + beatFromWire(loop.lengthBeats)
      : Infinity;
    const hold = loop?.lastBeat ?? target.lastBeat;
    if ((loop && end > canonicalBeat(loopEnd)) || (hold && end > beatFromWire(hold))) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "edit the source directly for repeated or held automation");
    }
    sourceEdit = { ...edit, start, end };
    if (lanes.length > 1 || clips.some((other) => other.laneId === laneId && other !== clip)) {
      const clipIndex = before.arrangementOrder.automationClips.indexOf(clip.id);
      if (clipIndex < 0) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip order missing");
      return { index, clip: clipIndex, edit: sourceEdit };
    }
  }
  return site ? { site, edit: sourceEdit } : { index, edit: sourceEdit };
}
