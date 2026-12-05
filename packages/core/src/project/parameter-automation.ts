import {
  beatToWire,
  ErrorCode,
  OxitoneError,
  parameterAutomationEditSchema,
  type ParameterAutomationEdit,
} from "@oxitone/protocol";
import { createAutomationNamespace } from "../automation/namespace.js";
import { parseAuthoring } from "../authoring-validation.js";
import type { Project } from "./project.js";

/** Bind any instrument, effect parameter, insert host control, or project tempo to one flat Playlist clip on a new Track. */
export function automateParameter(project: Project, input: ParameterAutomationEdit): void {
  project.assertMutable();
  const edit = parseAuthoring(parameterAutomationEditSchema, input, "project.automateParameter");
  const target = edit.target;
  // Validate the placement and curve before allocating a Track, lane or clip.
  beatToWire(edit.startBeat);
  if (beatToWire(edit.durationBeats).numerator <= 0)
    throw new OxitoneError(ErrorCode.AutomationRange, "automation clip duration cannot be represented");
  const priority = project.automationLanes.reduce((maximum, lane) => Math.max(maximum, lane.priority ?? 0), 0) + 1;
  if (priority > 0xffffffff) throw new OxitoneError(ErrorCode.BudgetExceeded, "automation priority exhausted");
  const source = createAutomationNamespace().curve(
    [
      { beat: 0, value: edit.value },
      { beat: edit.durationBeats, value: edit.value },
    ],
    edit.interpolation ?? "linear",
  );
  if (target.kind === "project") {
    const existingTempo = project.automationLanes.find(
      (lane) => lane.target.entityId === project.id && lane.target.parameterId === "tempo",
    );
    if (existingTempo && existingTempo.playback !== "playlist") {
      throw new OxitoneError(
        ErrorCode.TempoAutomationConflict,
        "a global tempo automation lane already exists for this project",
      );
    }
    if (existingTempo) {
      project.assertTempoClipNoOverlap({
        laneId: existingTempo.id,
        startBeat: edit.startBeat,
        durationBeats: edit.durationBeats,
        enabled: true,
      });
      const track = project.addTrack(edit.trackName);
      if (project.tracks.some((other) => other !== track && other.enabled && other.solo)) track.solo = true;
      project.createAutomationClip(existingTempo, track, edit.startBeat, edit.durationBeats);
      return;
    }
    const track = project.addTrack(edit.trackName);
    if (project.tracks.some((other) => other !== track && other.enabled && other.solo)) track.solo = true;
    const lane = project.addAutomationLane({ entityId: project.id, parameterId: "tempo" }, source, {
      playback: "playlist",
      combine: "replace",
      priority,
    });
    project.createAutomationClip(lane, track, edit.startBeat, edit.durationBeats);
    return;
  }
  const instance =
    target.kind === "instrument"
      ? project.channels[target.index]?.instrumentInstance
      : (target.kind === "channelInsert" ? project.channels[target.index] : project.mixerChannels[target.index])
          ?.effectInstances[target.slot];
  const config = instance?.config.toSpec();
  if (!instance || config?.pluginId !== target.pluginId || config?.pluginVersion !== target.pluginVersion)
    throw new OxitoneError(ErrorCode.EditTargetMissing, "automation target no longer identifies the same plugin");
  const track = project.addTrack(edit.trackName);
  // A new Track would otherwise be silenced by an existing solo, hiding its clip.
  if (project.tracks.some((other) => other !== track && other.enabled && other.solo)) track.solo = true;
  const binding =
    edit.scope === "effectHost"
      ? instance.host.param(edit.parameter as "mix" | "bypass")
      : instance.param(edit.parameter);
  const lane = binding.automate(source, { playback: "playlist", combine: "replace", priority });
  project.createAutomationClip(lane, track, edit.startBeat, edit.durationBeats);
}
