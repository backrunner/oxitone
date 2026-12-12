import type { InstrumentRef, ProjectSnapshot } from "@oxitone/protocol";

/** Translate only entity identities and typed references. User strings and opaque state are music data. */
export function translateProjectIds(snapshot: ProjectSnapshot, aliases: ReadonlyMap<string, string>): ProjectSnapshot {
  const result = structuredClone(snapshot);
  const id = (value: string) => aliases.get(value) ?? value;
  const routes = (map: Record<string, string> | undefined) => {
    if (map) for (const key of Object.keys(map)) map[key] = id(map[key]!);
  };
  const instance = (ref: InstrumentRef) => {
    if (ref.instanceId) ref.instanceId = id(ref.instanceId);
    routes(ref.resources);
    const state = ref.state;
    if (
      ref.pluginId === "oxitone.slicer" &&
      state &&
      typeof state === "object" &&
      "sampleId" in state &&
      typeof state.sampleId === "string"
    )
      state.sampleId = id(state.sampleId);
  };
  for (const marker of result.markers) marker.id = id(marker.id);
  for (const sample of result.samples) sample.id = id(sample.id);
  for (const track of result.tracks) {
    track.id = id(track.id);
    track.channelIds = track.channelIds.map(id);
    track.patternClipIds = track.patternClipIds.map(id);
    track.sampleClipIds = track.sampleClipIds.map(id);
  }
  for (const pattern of result.patterns) {
    pattern.id = id(pattern.id);
    for (const part of pattern.parts ?? []) {
      part.patternId = id(part.patternId);
      part.channelId = id(part.channelId);
    }
  }
  for (const clip of [...result.patternClips, ...result.sampleClips, ...(result.automationClips ?? [])]) {
    clip.id = id(clip.id);
    clip.trackId = id(clip.trackId);
    if ("patternId" in clip) clip.patternId = id(clip.patternId);
    else if ("sampleId" in clip) clip.sampleId = id(clip.sampleId);
    else clip.laneId = id(clip.laneId);
  }
  for (const channel of result.channels) {
    channel.id = id(channel.id);
    channel.mixerChannelId = id(channel.mixerChannelId);
    instance(channel.instrument);
    channel.effectChain.forEach(instance);
    routes(channel.outputRoutes);
    if (channel.midiRoutes)
      channel.midiRoutes = Object.fromEntries(
        Object.entries(channel.midiRoutes).map(([key, targets]) => [id(key), targets.map(id)]),
      );
  }
  for (const bus of result.mixerChannels) {
    bus.id = id(bus.id);
    bus.inserts.forEach(instance);
    for (const send of bus.sends) send.destinationId = id(send.destinationId);
    if (bus.insertRoutes)
      bus.insertRoutes = Object.fromEntries(
        Object.entries(bus.insertRoutes).map(([key, route]) => {
          routes(route.inputs);
          routes(route.outputs);
          return [id(key), route];
        }),
      );
  }
  for (const lane of result.automation) {
    lane.id = id(lane.id);
    lane.target.entityId = id(lane.target.entityId);
  }
  return result;
}
