import type { Track } from "../arrangement/track.js";
import type { Project } from "./project.js";

/** Convert a project-timeline beat into a Track's local beat clock (identity when Track follows project tempo). */
export function toTrackBeat(project: Project, track: Track, projectBeat: number): number {
  if (track.tempo === undefined) return projectBeat;
  return (project.beatToSeconds(projectBeat) * track.tempo) / 60;
}

/** Convert a Track's local beat into project-timeline beats (identity when Track follows project tempo). */
export function toProjectBeat(project: Project, track: Track, trackBeat: number): number {
  if (track.tempo === undefined) return trackBeat;
  return project.secondsToBeat((trackBeat * 60) / track.tempo);
}

/** Convert a project-beat span starting at `trackStartBeat` into the Track's local beat span. */
export function toTrackDuration(
  project: Project,
  track: Track,
  trackStartBeat: number,
  projectDurationBeats: number,
): number {
  if (track.tempo === undefined) return projectDurationBeats;
  const startGlobal = toProjectBeat(project, track, trackStartBeat);
  const endLocal = toTrackBeat(project, track, startGlobal + projectDurationBeats);
  return endLocal - trackStartBeat;
}
