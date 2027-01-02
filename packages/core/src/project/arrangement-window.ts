import { ErrorCode, OxitoneError, type ArrangementSingleEdit } from "@oxitone/protocol";
import { copyClip } from "../arrangement/copy.js";
import type { Project } from "./project.js";
import { toProjectBeat, toTrackBeat, toTrackDuration } from "./arrangement-clock.js";

function requireTarget<T>(value: T | undefined): T {
  if (value === undefined) {
    throw new OxitoneError(ErrorCode.EditTargetMissing, "Playlist resource or clip no longer exists");
  }
  return value;
}

/** Left-edge non-destructive trim advancing `sourceOffsetBeats` to preserve playback phase. */
export function applyTrimStart(project: Project, edit: Extract<ArrangementSingleEdit, { action: "trimStart" }>): void {
  if (edit.kind === "pattern") {
    const clip = requireTarget(project.tracks.flatMap((t) => t.clips)[edit.clip]);
    if (clip.pattern !== requireTarget(project.patterns[edit.resource])) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Pattern clip resource changed");
    }
    const newLocalStart = toTrackBeat(project, clip.track, edit.startBeat);
    const delta = newLocalStart - clip.startBeat;
    const nextOffset = clip.sourceOffsetBeats + delta;
    if (nextOffset < -1e-9) {
      throw new OxitoneError(ErrorCode.InvalidProject, "trimStart cannot precede source start");
    }
    const localDuration = toTrackDuration(project, clip.track, newLocalStart, edit.durationBeats);
    clip.relocate(clip.track, newLocalStart);
    clip.sourceOffsetBeats = Math.max(0, nextOffset);
    clip.clearLoopCount();
    if (clip.lastBeat !== undefined) clip.setLastBeat(newLocalStart + localDuration);
    else clip.durationBeats = localDuration;
    return;
  }
  if (edit.kind === "sample") {
    const clip = requireTarget(project.sampleClips[edit.clip]);
    if (clip.toSpec().sampleId !== requireTarget(project.samples[edit.resource]).id) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Sample clip resource changed");
    }
    const newLocalStart = toTrackBeat(project, clip.track, edit.startBeat);
    const delta = newLocalStart - clip.startBeat;
    const nextOffset = clip.sourceOffsetBeats + delta;
    if (nextOffset < -1e-9) {
      throw new OxitoneError(ErrorCode.InvalidProject, "trimStart cannot precede sample source start");
    }
    const localDuration = toTrackDuration(project, clip.track, newLocalStart, edit.durationBeats);
    const windowed = clip.toSpec().sourceOffsetBeats !== undefined;
    clip.relocate(clip.track, newLocalStart);
    clip.sourceOffsetBeats = Math.max(0, nextOffset);
    // Back at the source start, a window must not turn into a clip fitted to its duration.
    if (windowed) clip.markWindowed();
    clip.fitBeats(localDuration);
    return;
  }
  const lane = requireTarget(project.automationLanes[edit.resource]);
  const clip = requireTarget(project.automationClips[edit.clip]);
  if (clip.laneId !== lane.id) {
    throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip does not belong to lane");
  }
  const track = requireTarget(project.tracks.find((t) => t.id === clip.trackId));
  const delta = edit.startBeat - clip.startBeat;
  const nextOffset = clip.sourceOffsetBeats + delta;
  if (nextOffset < -1e-9) {
    throw new OxitoneError(ErrorCode.InvalidProject, "trimStart cannot precede automation source start");
  }
  clip.relocate(track, edit.startBeat);
  clip.sourceOffsetBeats = Math.max(0, nextOffset);
  clip.durationBeats = edit.durationBeats;
}

/** Phase-preserving clip split: right clip advances `sourceOffsetBeats` by the left duration. */
export function applySplit(project: Project, edit: Extract<ArrangementSingleEdit, { action: "split" }>): void {
  if (edit.kind === "pattern") {
    const clip = requireTarget(project.tracks.flatMap((t) => t.clips)[edit.clip]);
    if (clip.pattern !== requireTarget(project.patterns[edit.resource])) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Pattern clip resource changed");
    }
    const splitLocal = toTrackBeat(project, clip.track, edit.beat);
    const oldEnd =
      clip.lastBeat ?? clip.startBeat + (clip.durationBeats ?? clip.pattern.lengthBeats * (clip.loopCount ?? 1));
    if (splitLocal <= clip.startBeat + 1e-9 || splitLocal >= oldEnd - 1e-9) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "split beat must lie strictly inside the clip");
    }
    const leftDur = splitLocal - clip.startBeat;
    const rightDur = oldEnd - splitLocal;
    const rightOffset = clip.sourceOffsetBeats + leftDur;
    copyClip(project, clip, clip.track, splitLocal);
    const right = clip.track.clips.at(-1)!;
    clip.clearLoopCount();
    clip.clearLastBeat();
    clip.durationBeats = leftDur;
    right.clearLoopCount();
    right.clearLastBeat();
    right.durationBeats = rightDur;
    right.sourceOffsetBeats = rightOffset;
    return;
  }
  if (edit.kind === "sample") {
    const clip = requireTarget(project.sampleClips[edit.clip]);
    if (clip.toSpec().sampleId !== requireTarget(project.samples[edit.resource]).id) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Sample clip resource changed");
    }
    const splitLocal = toTrackBeat(project, clip.track, edit.beat);
    const fullDur =
      clip.durationBeats ??
      clip.sample.musicalLengthBeats ??
      (() => {
        const edits = clip.sample.edits;
        const frames = BigInt(edits?.endFrame ?? clip.sample.frames) - BigInt(edits?.startFrame ?? "0");
        const seconds = Number(frames) / clip.sample.sampleRate;
        return clip.track.tempo === undefined
          ? project.beatsForSeconds(toProjectBeat(project, clip.track, clip.startBeat), seconds)
          : (seconds * clip.track.tempo) / 60;
      })();
    const oldEnd = clip.startBeat + fullDur;
    if (splitLocal <= clip.startBeat + 1e-9 || splitLocal >= oldEnd - 1e-9) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "split beat must lie strictly inside the clip");
    }
    const leftDur = splitLocal - clip.startBeat;
    const rightDur = oldEnd - splitLocal;
    const rightOffset = clip.sourceOffsetBeats + leftDur;
    copyClip(project, clip, clip.track, splitLocal);
    const right = clip.track.sampleClips.at(-1)!;
    clip.markWindowed();
    clip.fitBeats(leftDur);
    right.fitBeats(rightDur);
    right.sourceOffsetBeats = rightOffset;
    return;
  }
  const lane = requireTarget(project.automationLanes[edit.resource]);
  const clip = requireTarget(project.automationClips[edit.clip]);
  if (clip.laneId !== lane.id) {
    throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip does not belong to lane");
  }
  const track = requireTarget(project.tracks.find((t) => t.id === clip.trackId));
  const oldEnd = clip.startBeat + clip.durationBeats;
  if (edit.beat <= clip.startBeat + 1e-9 || edit.beat >= oldEnd - 1e-9) {
    throw new OxitoneError(ErrorCode.EditScopeConflict, "split beat must lie strictly inside the clip");
  }
  const leftDur = edit.beat - clip.startBeat;
  const rightDur = oldEnd - edit.beat;
  const rightOffset = clip.sourceOffsetBeats + leftDur;
  clip.durationBeats = leftDur;
  const right = project.createAutomationClip(lane, track, edit.beat, rightDur);
  right.sourceOffsetBeats = rightOffset;
  if (clip.toSpec().enabled !== undefined) right.enabled = clip.enabled;
}
