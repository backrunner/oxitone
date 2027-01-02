import { ErrorCode, OxitoneError, trackBounceSchema, type EntityId, type TrackBounce } from "@oxitone/protocol";
import type { Track } from "../arrangement/track.js";
import { parseAuthoring } from "../authoring-validation.js";
import type { Channel } from "../channels/channel.js";
import { editPreflight } from "./edit-preflight.js";
import type { Project } from "./project.js";

/** Put a track's mixdown in its place as one atomic edit. */
export function bounceTrack(project: Project, input: TrackBounce): void {
  const edit = parseAuthoring(trackBounceSchema, input, "project.bounceTrack");
  applyBounce(editPreflight(project), edit);
  applyBounce(project, edit);
}

/** Channels the track plays itself, through its own list or the parts of its patterns. */
function ownChannels(track: Track): Set<EntityId> {
  const ids = new Set(track.channelIds);
  for (const clip of track.clips)
    if (clip.toSpec().enabled !== false) clip.pattern.parts.forEach((part) => ids.add(part.channelId));
  return ids;
}

/** Everything that sounds when the track plays, following MIDI connections. */
function soundingChannels(project: Project, track: Track): Channel[] {
  const reached = ownChannels(track);
  // A Set visits the entries added while it is iterated, so this follows whole chains.
  for (const id of reached) {
    const channel = project.channels.find((candidate) => candidate.id === id);
    for (const destinations of Object.values(channel?.midiRoutes ?? {})) destinations.forEach((to) => reached.add(to));
  }
  return project.channels.filter((channel) => reached.has(channel.id));
}

/** One file can only stand in for a track that reaches the mixer in one place. */
function singleBus(channels: readonly Channel[]): EntityId {
  const buses = new Set(channels.flatMap((c) => [c.mixerChannelId, ...Object.values(c.outputRoutes)]));
  const [bus] = buses;
  if (bus === undefined) throw new OxitoneError(ErrorCode.EditNotRepresentable, "This track has no channel to bounce");
  if (buses.size > 1)
    throw new OxitoneError(
      ErrorCode.EditNotRepresentable,
      "This track feeds several mixer buses, which one audio file cannot replace. Mix it down to a file instead",
    );
  return bus;
}

/** Parameters already printed into the file. Anything shared with another track still needs its automation. */
function printedEntities(project: Project, track: Track, channels: readonly Channel[]): Set<EntityId> {
  const others = project.tracks.filter((other) => other !== track);
  const shared = new Set(others.flatMap((other) => soundingChannels(project, other)));
  const own = channels.filter((channel) => !shared.has(channel));
  return new Set([
    ...own.flatMap((c) => [c.id, c.instrumentInstance.id, ...c.effectInstances.map((effect) => effect.id)]),
    ...track.sampleClips.map((clip) => clip.id),
  ]);
}

function applyBounce(project: Project, edit: TrackBounce): void {
  project.assertMutable();
  const track = project.tracks[edit.track];
  if (track === undefined) throw new OxitoneError(ErrorCode.EditTargetMissing, "The track no longer exists");
  if (!track.enabled)
    throw new OxitoneError(ErrorCode.EditNotRepresentable, "Switch the track on before bouncing it in place");
  const channels = soundingChannels(project, track);
  const bus = singleBus(channels);
  const printed = printedEntities(project, track, channels);

  const name = `${track.name ?? "Track"} (bounced)`;
  const channel = project.addChannel({
    name,
    mixerChannelId: bus,
    ...(channels.some((c) => c.solo) && { solo: true }),
  });
  const audio = project.addTrack(name).use(channel);
  if (track.mute) audio.mute = true;
  if (track.solo) audio.solo = true;
  const sample = project.importSampleRef({ ...edit.sample, id: "smp_bounce" });
  project.createSampleClip(audio, sample, project.beatsToBarBeat(0), { tempoSync: "off" });

  // A switched-off track no longer plays its automation clips. Keep the ones that control anything else.
  for (const clip of project.automationClips.filter((candidate) => candidate.trackId === track.id)) {
    const lane = project.automationLanes.find((candidate) => candidate.id === clip.laneId)!;
    if (!printed.has(lane.target.entityId)) clip.relocate(audio, clip.startBeat);
  }
  track.enabled = false;
}
