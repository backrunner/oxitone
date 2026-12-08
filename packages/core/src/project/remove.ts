import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import type { Channel } from "../channels/channel.js";
import type { MixerChannel } from "../channels/mixer-channel.js";
import type { Pattern } from "../patterns/pattern.js";
import type { ProjectAutomation } from "./automation.js";
import type { Project } from "./project.js";

/** Detach all references to `channel` before removing it from the project list. */
export function detachChannelReferences(
  project: Project,
  channel: Channel,
  patterns: Iterable<Pattern>,
  automation: ProjectAutomation,
): void {
  for (const pattern of patterns) {
    if (pattern.parts.some((part) => part.channelId === channel.id)) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "cannot remove a channel referenced by a multi-part pattern");
    }
  }
  const ownedIds = new Set<string>([
    channel.id,
    channel.instrumentInstance.id,
    ...channel.effectInstances.map((instance) => instance.id),
  ]);
  automation.removeLanesForEntities(ownedIds);
  for (const track of project.tracks) track.removeChannelId(channel.id);
  for (const other of project.channels) {
    if (other === channel) continue;
    for (const instance of [other.instrumentInstance, ...other.effectInstances]) {
      const dests = other.midiRoutes[instance.id];
      if (!dests?.includes(channel.id)) continue;
      const remaining = dests
        .filter((id) => id !== channel.id)
        .map((id) => project.channels.find((candidate) => candidate.id === id))
        .filter((candidate): candidate is Channel => candidate !== undefined);
      other.routeMidi(instance, remaining);
    }
  }
}

/** Reroute channels and clean sends, insert routes and automation before removing `bus`. */
export function detachBusReferences(project: Project, bus: MixerChannel, automation: ProjectAutomation): void {
  if (bus.isMaster) throw new OxitoneError(ErrorCode.InvalidProject, "Master bus cannot be removed");
  const ownedIds = new Set<string>([bus.id, ...bus.effectInstances.map((instance) => instance.id)]);
  automation.removeLanesForEntities(ownedIds);
  for (const other of project.mixerChannels) {
    if (other === bus) continue;
    if (other.sends.some((send) => send.destinationId === bus.id)) other.removeSend(bus);
    for (const lane of [...automation.lanes]) {
      if (lane.target.entityId !== other.id || lane.target.parameterId !== `send.${bus.id}.ratio`) continue;
      for (const clip of [...automation.clips]) {
        if (clip.laneId === lane.id) automation.removeAutomationClip(clip);
      }
      automation.removeAutomationLane(lane);
    }
    for (const instance of other.effectInstances) {
      const routing = other.insertRoutes[instance.id];
      if (!routing) continue;
      const inputs = routing.inputs
        ? Object.fromEntries(Object.entries(routing.inputs).filter(([, id]) => id !== bus.id))
        : undefined;
      const outputs = routing.outputs
        ? Object.fromEntries(Object.entries(routing.outputs).filter(([, id]) => id !== bus.id))
        : undefined;
      const next = {
        ...(inputs && Object.keys(inputs).length > 0 ? { inputs } : {}),
        ...(outputs && Object.keys(outputs).length > 0 ? { outputs } : {}),
      };
      other.routeInsert(instance, Object.keys(next).length > 0 ? next : undefined);
    }
  }
  for (const channel of project.channels) {
    if (channel.mixerChannelId === bus.id) channel.mixerChannelId = project.masterMixerChannelId;
    const aux = channel.outputRoutes;
    if (Object.values(aux).includes(bus.id)) {
      channel.outputRoutes = Object.fromEntries(Object.entries(aux).filter(([, id]) => id !== bus.id));
    }
  }
}
