import { ErrorCode, OxitoneError, type ProjectEdit } from "@oxitone/protocol";
import { sourceNoteInput } from "../source/notes.js";
import type { Project } from "./project.js";

function requireTarget<T>(value: T | undefined, message = "Project edit target no longer exists"): T {
  if (value === undefined) throw new OxitoneError(ErrorCode.EditTargetMissing, message);
  return value;
}

/** Apply structural CRUD, mixer routing, timeline and clip-property ProjectEdit commands. */
export function applyStructureEdit(project: Project, edit: ProjectEdit): boolean {
  switch (edit.kind) {
    case "createPattern": {
      const pattern = project.addPattern({
        lengthBeats: edit.lengthBeats,
        ...(edit.name === undefined ? {} : { name: edit.name }),
        notes: edit.notes?.map(sourceNoteInput) ?? [],
      });
      if (edit.placeOnNewTrack !== undefined) {
        const name = edit.placeOnNewTrack;
        const channel = project.addChannel({ name, level: 0.5 });
        project.addTrack(name).use(channel).add(pattern).at({ bar: 1 });
      }
      return true;
    }
    case "createTrack": {
      const channels = (edit.channels ?? []).map((i) => requireTarget(project.channels[i]));
      const track = project.addTrack(edit.name);
      for (const channel of channels) track.use(channel);
      if (edit.tempo !== undefined) track.tempo = edit.tempo;
      return true;
    }
    case "renameTrack": {
      requireTarget(project.tracks[edit.index]).name = edit.name ?? undefined;
      return true;
    }
    case "removeTrack": {
      project.removeTrack(requireTarget(project.tracks[edit.index]));
      return true;
    }
    case "trackChannels": {
      const track = requireTarget(project.tracks[edit.index]);
      const channels = edit.channels.map((i) => requireTarget(project.channels[i]));
      track.setChannels(channels);
      return true;
    }
    case "trackTempo": {
      const track = requireTarget(project.tracks[edit.index]);
      if (edit.bpm !== null && project.automationClips.some((clip) => clip.trackId === track.id)) {
        throw new OxitoneError(
          ErrorCode.EditScopeConflict,
          "Tracks containing automation clips must follow project tempo",
        );
      }
      track.tempo = edit.bpm ?? undefined;
      return true;
    }
    case "createChannel": {
      const bus =
        edit.mixerChannelIndex === undefined ? undefined : requireTarget(project.mixerChannels[edit.mixerChannelIndex]);
      project.addChannel({
        ...(edit.name === undefined ? {} : { name: edit.name }),
        ...(bus === undefined ? {} : { mixerChannelId: bus.id }),
        ...(edit.instrument === undefined ? {} : { instrument: edit.instrument }),
      });
      return true;
    }
    case "renameChannel": {
      requireTarget(project.channels[edit.index]).name = edit.name ?? undefined;
      return true;
    }
    case "removeChannel": {
      project.removeChannel(requireTarget(project.channels[edit.index]));
      return true;
    }
    case "channelRoute": {
      const channel = requireTarget(project.channels[edit.index]);
      if (edit.mixerChannelIndex !== undefined) {
        channel.mixerChannelId = requireTarget(project.mixerChannels[edit.mixerChannelIndex]).id;
      }
      if (edit.swing !== undefined) channel.swing = edit.swing;
      return true;
    }
    case "createBus": {
      project.addMixerChannel(edit.name === undefined ? {} : { name: edit.name });
      return true;
    }
    case "renameBus": {
      requireTarget(project.mixerChannels[edit.index]).name = edit.name ?? undefined;
      return true;
    }
    case "removeBus": {
      project.removeMixerChannel(requireTarget(project.mixerChannels[edit.index]));
      return true;
    }
    case "busSend": {
      const source = requireTarget(project.mixerChannels[edit.index]);
      const dest = requireTarget(project.mixerChannels[edit.destinationIndex]);
      source.send(dest, {
        ratio: edit.ratio,
        ...(edit.preFader === undefined ? {} : { preFader: edit.preFader }),
        ...(edit.sidechain === undefined ? {} : { sidechain: edit.sidechain }),
      });
      return true;
    }
    case "removeBusSend": {
      const source = requireTarget(project.mixerChannels[edit.index]);
      const dest = requireTarget(project.mixerChannels[edit.destinationIndex]);
      source.removeSend(dest);
      return true;
    }
    case "busMasterSend": {
      requireTarget(project.mixerChannels[edit.index]).masterSendRatio = edit.ratio;
      return true;
    }
    case "tempoMap": {
      if (
        project.automationLanes.some(
          (lane) => lane.target.entityId === project.id && lane.target.parameterId === "tempo",
        )
      ) {
        throw new OxitoneError(ErrorCode.EditScopeConflict, "Tempo is automated; edit its automation instead");
      }
      project.setTempoMap(
        edit.segments.map((seg) => ({
          startBeat: seg.startBeat,
          bpm: seg.bpm,
          ...(seg.curve === undefined ? {} : { curve: seg.curve }),
        })),
      );
      return true;
    }
    case "timeSignatureMap": {
      project.setTimeSignatureMap(edit.segments);
      return true;
    }
    case "markers": {
      project.setMarkers(
        edit.markers.map((marker) => ({
          startBeat: marker.startBeat,
          ...(marker.name === undefined ? {} : { name: marker.name }),
        })),
      );
      return true;
    }
    case "patternClip": {
      const clip = requireTarget(project.tracks.flatMap((t) => t.clips)[edit.clip]);
      if (edit.loopCount === null) clip.clearLoopCount();
      if (edit.lastBeat === null) clip.clearLastBeat();
      if (edit.loopCount !== undefined && edit.loopCount !== null) {
        clip.clearLastBeat();
        clip.loop(edit.loopCount);
      }
      if (edit.lastBeat !== undefined && edit.lastBeat !== null) {
        clip.clearLoopCount();
        clip.setLastBeat(edit.lastBeat);
      }
      if (edit.transpose !== undefined) clip.transpose(edit.transpose);
      if (edit.velocityScale !== undefined) clip.velocityScale(edit.velocityScale);
      if (edit.probability !== undefined) clip.probability(edit.probability);
      if (edit.sourceSeed !== undefined) clip.sourceSeed = edit.sourceSeed;
      if (edit.sourceOffsetBeats !== undefined) clip.sourceOffsetBeats = edit.sourceOffsetBeats;
      return true;
    }
    case "sampleClip": {
      const clip = requireTarget(project.sampleClips[edit.clip]);
      if (edit.gain !== undefined) clip.gain = edit.gain;
      if (edit.pan !== undefined) clip.pan = edit.pan;
      if (edit.rate !== undefined) clip.rate = edit.rate;
      if (edit.tempoSync !== undefined) clip.tempoSync = edit.tempoSync;
      if (edit.sourceOffsetBeats !== undefined) clip.sourceOffsetBeats = edit.sourceOffsetBeats;
      return true;
    }
    default:
      return false;
  }
}
