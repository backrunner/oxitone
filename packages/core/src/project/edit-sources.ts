import { ErrorCode, OxitoneError, type ProjectEdit } from "@oxitone/protocol";
import { Pattern } from "../patterns/pattern.js";
import { pluginConfig } from "../plugins/plugin-config.js";
import { sourceNoteInput } from "../source/notes.js";
import { patternFromSource, patternSourceOf } from "../source/pattern-values.js";
import type { Project } from "./project.js";

function requireTarget<T>(value: T | undefined, message = "Project edit target no longer exists"): T {
  if (value === undefined) throw new OxitoneError(ErrorCode.EditTargetMissing, message);
  return value;
}

function applyPatternReplacement(project: Project, base: Pattern, next: Pattern, clipIndex?: number): void {
  if (clipIndex === undefined) {
    const preserved = patternFromSource(patternSourceOf(next), {
      id: base.id,
      ...(next.name === undefined ? {} : { name: next.name }),
    });
    project.replacePattern(base, preserved);
    return;
  }
  const clips = project.tracks.flatMap((track) => track.clips);
  const targetClip = requireTarget(clips[clipIndex]);
  if (targetClip.pattern !== base) {
    throw new OxitoneError(ErrorCode.EditScopeConflict, "selected clip does not reference this Pattern");
  }
  const shared =
    clips.filter((clip) => clip.pattern === base).length > 1 ||
    project.patterns.some((pattern) => pattern.parts.some((part) => part.pattern === base));
  if (!shared) {
    const preserved = patternFromSource(patternSourceOf(next), {
      id: base.id,
      ...(next.name === undefined ? {} : { name: next.name }),
    });
    project.replacePattern(base, preserved);
    return;
  }
  project.detachClipPattern(targetClip, next);
}

/** Update instrument or effect parameters/host/state in place while preserving instance identity. */
export function applyPluginParameters(
  project: Project,
  edit: Extract<ProjectEdit, { kind: "pluginParameters" }>,
): void {
  if (edit.owner === "channel" && edit.slot === undefined) {
    const channel = requireTarget(project.channels[edit.index]);
    let config = pluginConfig("instrument", channel.instrument);
    if (edit.parameters) {
      config = edit.replaceParameters
        ? config.replaceParameters(edit.parameters)
        : config.withParameters(edit.parameters);
    }
    if (edit.state !== undefined) config = config.withState(edit.state);
    channel.updateInstance(channel.instrumentInstance, config.toSpec());
    return;
  }
  const owner = requireTarget(
    edit.owner === "channel" ? project.channels[edit.index] : project.mixerChannels[edit.index],
  );
  const slot = requireTarget(edit.slot, "effect parameter edits require a slot index");
  const instance = requireTarget(owner.effectInstances[slot]);
  const current = requireTarget(("effectChain" in owner ? owner.effectChain : owner.inserts)[slot]);
  let config = pluginConfig("effect", current);
  if (edit.parameters) {
    config = edit.replaceParameters
      ? config.replaceParameters(edit.parameters)
      : config.withParameters(edit.parameters);
  }
  if (edit.host) config = config.withHost(edit.host);
  if (edit.state !== undefined) config = config.withState(edit.state);
  owner.updateInstance(instance, config.toSpec());
}

/** Apply sparse note edits to a leaf Pattern (or detach one clip placement) by builder index. */
export function applyPatternNotes(project: Project, edit: Extract<ProjectEdit, { kind: "patternNotes" }>): void {
  const base = requireTarget(project.patterns[edit.index]);
  if (base.parts.length > 0) {
    throw new OxitoneError(ErrorCode.EditNotRepresentable, "Select a Channel part to edit this Pattern");
  }
  const edited = base.edit(edit.operations, edit.lengthBeats === undefined ? {} : { lengthBeats: edit.lengthBeats });
  if (edited === base) return;
  applyPatternReplacement(project, base, edited, edit.clip);
}

/** Materialize a leaf Pattern (or one clip placement) into an explicit literal note list by builder index. */
export function applyPatternLiteral(project: Project, edit: Extract<ProjectEdit, { kind: "patternLiteral" }>): void {
  const base = requireTarget(project.patterns[edit.index]);
  if (base.parts.length > 0) {
    throw new OxitoneError(ErrorCode.EditNotRepresentable, "Select a Channel part to edit this Pattern");
  }
  const literal = new Pattern({
    lengthBeats: edit.lengthBeats,
    ...(edit.name !== undefined ? { name: edit.name } : base.name !== undefined ? { name: base.name } : {}),
    notes: edit.notes.map(sourceNoteInput),
  });
  applyPatternReplacement(project, base, literal, edit.clip);
}

/** Replace a beat range on an AutomationLane source by builder index (detaching shared clip if needed). */
export function applyAutomationRange(project: Project, edit: Extract<ProjectEdit, { kind: "automationRange" }>): void {
  const lane = requireTarget(project.automationLanes[edit.index]);
  const range = {
    start: edit.edit.start,
    end: edit.edit.end,
    ...(edit.edit.fadeBeats === undefined ? {} : { fadeBeats: edit.edit.fadeBeats }),
  };
  const nextSource = lane.source.replaceRange(range, edit.edit.points);
  if (edit.clip !== undefined) {
    const clip = requireTarget(project.automationClips[edit.clip]);
    if (clip.laneId !== lane.id) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "selected clip does not reference this AutomationLane");
    }
    const enabledSiblings = project.automationClips.filter(
      (candidate) => candidate.laneId === lane.id && candidate.enabled,
    );
    if (enabledSiblings.length > 1) {
      project.detachAutomationClip(clip, nextSource);
      return;
    }
  }
  lane.replaceSource(nextSource);
  project.touch();
}
