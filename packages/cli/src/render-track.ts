import { ErrorCode, OxitoneError, type ProjectSnapshot, type RenderOptions } from "@oxitone/protocol";

type Tracks = ProjectSnapshot["tracks"];

const label = (track: Tracks[number]) => (track.name === undefined ? track.id : `${track.name} (${track.id})`);

/** An ID wins over a name. A name must belong to exactly one track. */
function findTrack(tracks: Tracks, wanted: string): string {
  if (tracks.some((track) => track.id === wanted)) return wanted;
  const named = tracks.filter((track) => track.name === wanted);
  if (named.length === 1) return named[0]!.id;
  const message =
    named.length > 1
      ? `Several tracks are named ${JSON.stringify(wanted)}. Use an ID: ${named.map((track) => track.id).join(", ")}`
      : `No track ${JSON.stringify(wanted)}. Tracks: ${tracks.map(label).join(", ") || "none"}`;
  throw new OxitoneError(ErrorCode.InvalidProject, message, { details: { path: "track" } });
}

/** `--track` takes a name or an ID. The engine only knows IDs, so resolve it once the project is loaded. */
export function resolveRenderTrack(snapshot: ProjectSnapshot, options: RenderOptions): RenderOptions {
  if (options.track === undefined) return options;
  return { ...options, track: { ...options.track, id: findTrack(snapshot.tracks, options.track.id) } };
}

/** Keep a default output readable and inside its folder whatever the track is called. */
export function trackFileSuffix(wanted: string): string {
  return "-" + wanted.replace(/[^\p{L}\p{N}_ .-]/gu, "_");
}
