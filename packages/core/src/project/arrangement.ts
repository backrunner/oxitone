//! Playlist edits mutate authoring builders only; native compilation remains authoritative.
import {
  arrangementEditSchema,
  ErrorCode,
  OxitoneError,
  type ArrangementEdit,
  type ArrangementSingleEdit,
} from "@oxitone/protocol";
import { arrangeBatch } from "./arrangement-batch.js";
import { toTrackBeat, toTrackDuration } from "./arrangement-clock.js";
import { applySplit, applyTrimStart } from "./arrangement-window.js";
import { applyPaste, pasteArrangement } from "./arrangement-paste.js";
import type { Project } from "./project.js";
import { copyClip } from "../arrangement/copy.js";
import { parseAuthoring } from "../authoring-validation.js";

export function arrange(project: Project, input: ArrangementEdit): void {
  const edit = parseAuthoring(arrangementEditSchema, input, "project.arrange");
  if (edit.action === "batch") arrangeBatch(project, edit.edits, applyArrangement);
  else if (edit.action === "paste") pasteArrangement(project, edit);
  else applyArrangement(project, edit);
}

function applyArrangement(project: Project, edit: ArrangementSingleEdit): void {
  if (edit.action === "paste") {
    applyPaste(project, edit);
    return;
  }
  if (edit.action === "trimStart") {
    project.assertMutable();
    applyTrimStart(project, edit);
    project.touch();
    return;
  }
  if (edit.action === "split") {
    project.assertMutable();
    applySplit(project, edit);
    project.touch();
    return;
  }
  const require = <T>(value: T | undefined): T => {
    if (value === undefined)
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Playlist resource or Track no longer exists");
    return value;
  };
  project.assertMutable();
  const track = "track" in edit ? require(project.tracks[edit.track]) : undefined;
  if (edit.kind === "automation") {
    if (track?.tempo !== undefined) {
      throw new OxitoneError(
        ErrorCode.EditNotRepresentable,
        "Automation clips require a Track following project tempo",
      );
    }
    const lane = require(project.automationLanes[edit.resource]);
    if (edit.action === "place") {
      project.createAutomationClip(lane, require(project.tracks[edit.track]), edit.startBeat, edit.durationBeats);
    } else {
      const clip = require(project.automationClips[edit.clip]);
      if (clip.laneId !== lane.id)
        throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip does not belong to lane");
      if (edit.action === "remove") {
        project.removeAutomationClip(clip);
      } else if (edit.action === "enable") {
        clip.enabled = edit.enabled;
      } else if (edit.action === "resize") {
        clip.durationBeats = edit.durationBeats;
      } else if (edit.action === "duplicate") {
        const copy = project.createAutomationClip(lane, track!, edit.startBeat, clip.durationBeats);
        if (clip.sourceOffsetBeats) copy.sourceOffsetBeats = clip.sourceOffsetBeats;
        if (clip.toSpec().enabled !== undefined) copy.enabled = clip.enabled;
      } else {
        clip.relocate(track!, edit.startBeat);
      }
    }
    return;
  }
  if (edit.action !== "place") {
    if (edit.kind === "pattern") {
      const clip = require(project.tracks.flatMap((t) => t.clips)[edit.clip]);
      if (clip.pattern !== require(project.patterns[edit.resource]))
        throw new OxitoneError(ErrorCode.EditTargetMissing, "Pattern clip resource changed");
      if (edit.action === "remove") clip.track.detachClip(clip);
      else if (edit.action === "enable") clip.enabled(edit.enabled);
      else if (edit.action === "resize") {
        const localDuration = toTrackDuration(project, clip.track, clip.startBeat, edit.durationBeats);
        if (clip.lastBeat !== undefined) clip.setLastBeat(clip.startBeat + localDuration);
        else clip.durationBeats = localDuration;
      } else if (edit.action === "duplicate") {
        copyClip(project, clip, track!, toTrackBeat(project, track!, edit.startBeat));
      } else if (edit.action === "move") {
        clip.relocate(track!, toTrackBeat(project, track!, edit.startBeat));
      }
    } else {
      const clip = require(project.sampleClips[edit.clip]);
      if (clip.toSpec().sampleId !== require(project.samples[edit.resource]).id)
        throw new OxitoneError(ErrorCode.EditTargetMissing, "Sample clip resource changed");
      if (edit.action === "remove") clip.track.detachSampleClip(clip);
      else if (edit.action === "enable") clip.enabled = edit.enabled;
      else if (edit.action === "fitSample") {
        clip.fitBeats(toTrackDuration(project, clip.track, clip.startBeat, edit.durationBeats));
      } else if (edit.action === "duplicate") {
        copyClip(project, clip, track!, toTrackBeat(project, track!, edit.startBeat));
      } else if (edit.action === "move") {
        clip.relocate(track!, toTrackBeat(project, track!, edit.startBeat));
      }
    }
    project.touch();
    return;
  }
  if (edit.kind === "pattern") {
    const pattern = require(project.patterns[edit.resource]);
    const existing = project.tracks.flatMap((t) => t.clips).find((c) => c.pattern === pattern);
    if (track!.channelIds.length === 0 && existing) {
      for (const id of existing.track.channelIds) {
        const channel = project.channels.find((candidate) => candidate.id === id);
        if (channel) track!.use(channel);
      }
    }
    const localStart = toTrackBeat(project, track!, edit.startBeat);
    const clip = project.createPatternClip(track!, pattern, localStart);
    if (edit.durationBeats !== undefined) {
      clip.durationBeats = toTrackDuration(project, track!, localStart, edit.durationBeats);
    }
  } else {
    const sample = require(project.samples[edit.resource]);
    const localStart = toTrackBeat(project, track!, edit.startBeat);
    const localDuration =
      edit.durationBeats === undefined ? undefined : toTrackDuration(project, track!, localStart, edit.durationBeats);
    project.createSampleClip(track!, sample, project.beatsToBarBeat(localStart), {
      ...(localDuration !== undefined ? { durationBeats: localDuration } : {}),
    });
  }
}
