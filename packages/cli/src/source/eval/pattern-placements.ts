import type { ProjectSnapshot } from "@oxitone/protocol";
import type { SourceSite } from "../plugins/project-instrument.js";

interface PatternUsage {
  clips: string[];
  references: number;
}

export type PatternUsageIndex = ReadonlyMap<string, Readonly<PatternUsage>>;

interface Arrangement {
  patterns: readonly { id: string; parts?: readonly { patternId: string }[] | undefined }[];
  patternClips: readonly Pick<ProjectSnapshot["patternClips"][number], "id" | "patternId">[];
}

/** Count a placed parent once per child, even if two of its parts play that child.
 * Only direct placements may be offered for an edit on one clip. */
export function indexPatternUsage(snapshot: Arrangement): PatternUsageIndex {
  const usage = new Map<string, PatternUsage>();
  for (const pattern of snapshot.patterns) usage.set(pattern.id, { clips: [], references: 0 });
  for (const clip of snapshot.patternClips) {
    const item = usage.get(clip.patternId);
    if (!item) continue;
    item.clips.push(clip.id);
    item.references++;
  }
  for (const parent of snapshot.patterns) {
    if (!parent.parts?.length) continue;
    const count = usage.get(parent.id)!.clips.length;
    if (!count) continue;
    for (const id of new Set(parent.parts.map((part) => part.patternId))) {
      const child = usage.get(id);
      if (child && id !== parent.id) child.references += count;
    }
  }
  return usage;
}

/** Limit local edits to a capture enclosing this exact expression in this file.
 * Preserve capture order: a fluent call can report one clip at multiple boundaries. */
export function localPlacements(
  usage: PatternUsageIndex,
  anchors: ReadonlyMap<string, SourceSite>,
  captures: readonly { handle: string; clipId: string }[],
): (patternId: string, site: SourceSite) => string[] {
  const patternByClip = new Map<string, string>();
  for (const [id, item] of usage) {
    for (const clip of item.clips) patternByClip.set(clip, id);
  }
  const owners = new Map<string, { boundary: SourceSite; clipId: string }[]>();
  for (const { handle, clipId } of captures) {
    const boundary = anchors.get(handle);
    const id = patternByClip.get(clipId);
    if (!boundary || id === undefined) continue;
    const group = owners.get(id);
    if (group) group.push({ boundary, clipId });
    else owners.set(id, [{ boundary, clipId }]);
  }
  return (id, site) => {
    const matches = new Set<string>();
    for (const { boundary, clipId } of owners.get(id) ?? []) {
      if (encloses(boundary, site)) matches.add(clipId);
    }
    return [...matches];
  };
}

export function encloses(boundary: SourceSite | undefined, site: SourceSite): boolean {
  return (
    boundary?.fileName === site.fileName &&
    boundary.anchor.start <= site.anchor.start &&
    boundary.anchor.end >= site.anchor.end
  );
}
