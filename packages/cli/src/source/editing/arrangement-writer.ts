import {
  canonicalEncode,
  ErrorCode,
  OxitoneError,
  type ArrangementEdit,
  type ProjectSnapshot,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { appendProjectEdit, expectProject, restoreProject, type ExpectedProject } from "./project-edit-writer.js";

/** Patch the captured final Project value, never an inferred identifier or source ordinal. */
export function writeArrangement(before: ProjectEvaluation, files: ReadonlyMap<string, string>, edit: ArrangementEdit) {
  const project = restoreProject(before);
  const original = project.snapshot();
  project.arrange(edit);
  const expected = expectProject(project);
  if (canonicalEncode({ ...original, revision: 0 }) === canonicalEncode({ ...expected.snapshot, revision: 0 }))
    return undefined;
  return { files: appendProjectEdit(before, files, "arrange", edit).files, expected };
}

const ALLOCATED = [
  "patterns",
  "tracks",
  "samples",
  "channels",
  "mixerChannels",
  "automation",
  "patternClips",
  "sampleClips",
  "automationClips",
] as const;

/** Newly allocated identities may differ on restore; every existing entity and all music must match. */
export function assertArrangement(
  before: ProjectSnapshot,
  expected: ExpectedProject,
  actual: Pick<ProjectEvaluation, "frame" | "arrangementOrder">,
): void {
  const result = actual.frame.snapshot;
  const aliases = new Map<string, string>();
  for (const key of ALLOCATED) {
    // Both builders run the same edit after the same existing entities, so new identities correspond
    // by creation order. Canonical snapshots sort generated IDs, whose order is unrelated across builders.
    const old = new Set((before[key] ?? []).map((item) => item.id));
    if (key === "mixerChannels") old.add("mix_master");
    const a = expected.order[key].filter((id) => !old.has(id));
    const b = actual.arrangementOrder[key].filter((id) => !old.has(id));
    if (a.length !== b.length) fail();
    a.forEach((id, i) => aliases.set(id, b[i]!));
  }
  const oldMarkers = new Set(before.markers.map((marker) => marker.id));
  const markerKey = (marker: ProjectSnapshot["markers"][number]) =>
    canonicalEncode({ startBeat: marker.startBeat, name: marker.name ?? "" });
  const newExpectedMarkers = expected.snapshot.markers
    .filter((marker) => !oldMarkers.has(marker.id))
    .sort((a, b) => markerKey(a).localeCompare(markerKey(b)));
  const newActualMarkers = result.markers
    .filter((marker) => !oldMarkers.has(marker.id))
    .sort((a, b) => markerKey(a).localeCompare(markerKey(b)));
  if (newExpectedMarkers.length !== newActualMarkers.length) fail();
  newExpectedMarkers.forEach((marker, i) => aliases.set(marker.id, newActualMarkers[i]!.id));
  for (const channel of expected.snapshot.channels) {
    const other = result.channels.find((item) => item.id === aliases.get(channel.id));
    if (other && channel.instrument.instanceId && other.instrument.instanceId)
      aliases.set(channel.instrument.instanceId, other.instrument.instanceId);
  }
  const instances = (snapshot: ProjectSnapshot) => [
    ...snapshot.channels.flatMap((c) => [c.instrument, ...(c.effectChain ?? [])]),
    ...snapshot.mixerChannels.flatMap((b) => b.inserts ?? []),
  ];
  const oldInstances = new Set(instances(before).map((ref) => ref.instanceId));
  for (const key of ["channels", "mixerChannels"] as const) {
    for (const owner of expected.snapshot[key]) {
      const other = result[key].find((item) => item.id === (aliases.get(owner.id) ?? owner.id));
      if (!other) fail();
      const refs = (item: typeof owner) =>
        "instrument" in item ? [item.instrument, ...(item.effectChain ?? [])] : (item.inserts ?? []);
      const a = refs(owner),
        b = refs(other);
      if (a.length !== b.length) fail();
      a.forEach((ref, i) => {
        const aId = ref.instanceId,
          bId = b[i]!.instanceId;
        if (aId && bId && !oldInstances.has(aId) && !oldInstances.has(bId)) aliases.set(aId, bId);
      });
    }
  }
  const translated = JSON.parse(JSON.stringify(expected.snapshot), (_key, value: unknown) =>
    typeof value === "string" ? (aliases.get(value) ?? value) : value,
  ) as ProjectSnapshot;
  translated.revision = result.revision;
  for (const key of ALLOCATED) translated[key]?.sort((a, b) => a.id.localeCompare(b.id));
  translated.markers.sort((a, b) => a.id.localeCompare(b.id));
  if (canonicalEncode(translated) !== canonicalEncode(result)) fail();
}
function fail(): never {
  throw new OxitoneError(ErrorCode.EditScopeConflict, "Project transaction changed data outside the requested edit");
}
