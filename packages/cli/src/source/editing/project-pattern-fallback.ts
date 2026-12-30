import { Pattern } from "@oxitone/core";
import {
  ErrorCode,
  OxitoneError,
  type NoteEdit,
  type PatternSourceDocument,
  type ProjectEdit,
  type SourceNote,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { FALLBACK_PATTERN_CLIP_PREFIX, FALLBACK_PATTERN_PREFIX } from "../document/project-fallback-sites.js";
import { noteEditExtent } from "./pattern-extent.js";
import { appendProjectEdit } from "./project-edit-writer.js";
import { writeProjectPatternLiteral } from "./project-pattern-literal.js";
import { selectProjectSite } from "./project-site.js";

export interface FallbackPatternTarget {
  readonly patternId: string;
  readonly patternIndex: number;
  readonly clipId?: string;
  readonly clipIndex?: number;
  readonly source: PatternSourceDocument;
}

export function resolveFallbackPattern(
  before: ProjectEvaluation,
  rawHandle: string,
  placement?: string,
): FallbackPatternTarget | undefined {
  if (rawHandle.startsWith(FALLBACK_PATTERN_PREFIX)) {
    if (placement) {
      throw new OxitoneError(
        ErrorCode.EditScopeConflict,
        "this source boundary does not isolate the selected placement",
      );
    }
    const patternId = rawHandle.slice(FALLBACK_PATTERN_PREFIX.length);
    const patternIndex = before.arrangementOrder.patterns.indexOf(patternId);
    const source = before.patternSources[patternId];
    if (patternIndex < 0 || !source) return undefined;
    return { patternId, patternIndex, source };
  }
  if (rawHandle.startsWith(FALLBACK_PATTERN_CLIP_PREFIX)) {
    const clipId = rawHandle.slice(FALLBACK_PATTERN_CLIP_PREFIX.length);
    if (placement && placement !== clipId) {
      throw new OxitoneError(
        ErrorCode.EditScopeConflict,
        "this source boundary does not isolate the selected placement",
      );
    }
    const clip = before.frame.snapshot.patternClips.find((item) => item.id === clipId);
    if (!clip) return undefined;
    const patternIndex = before.arrangementOrder.patterns.indexOf(clip.patternId);
    const clipIndex = before.arrangementOrder.patternClips.indexOf(clipId);
    const source = before.patternSources[clip.patternId];
    if (patternIndex < 0 || clipIndex < 0 || !source) return undefined;
    return { patternId: clip.patternId, patternIndex, clipId, clipIndex, source };
  }
  return undefined;
}

function toSourceNotes(pattern: Pattern): SourceNote[] {
  return pattern.notes.map((note) => ({
    pitch: note.pitch,
    start: note.start,
    duration: note.duration,
    velocity: note.velocity,
    ...(note.offVelocity === undefined ? {} : { offVelocity: note.offVelocity }),
    ...(note.chance === undefined ? {} : { chance: note.chance }),
    ...(note.voice === undefined ? {} : { voice: note.voice }),
    ...(note.tags === undefined ? {} : { tags: [...note.tags] }),
  }));
}

export function writeFallbackPatternCandidate(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  target: FallbackPatternTarget,
  operations: readonly NoteEdit[],
  mode: "edit" | "materialize",
) {
  const projectSite = selectProjectSite(before);
  const lengthBeats = noteEditExtent(target.source, operations);
  const base = Pattern.fromSource(target.source);
  const edited = base.edit(operations, lengthBeats === undefined ? {} : { lengthBeats });
  if (mode === "materialize") {
    const detached = new Pattern({
      lengthBeats: edited.lengthBeats,
      notes: edited.notes,
      ...(edited.name === undefined ? {} : { name: edited.name }),
    });
    const edit: ProjectEdit = {
      kind: "patternLiteral",
      index: target.patternIndex,
      ...(target.clipIndex === undefined ? {} : { clip: target.clipIndex }),
      lengthBeats: detached.lengthBeats,
      ...(detached.name === undefined ? {} : { name: detached.name }),
      notes: toSourceNotes(detached),
    };
    return {
      files: appendProjectEdit(before, files, "configure", edit).files,
      source: detached.toSource(),
      fileName: projectSite.fileName,
      summary: {
        beforeNotes: base.notes.length,
        afterNotes: detached.notes.length,
        retainsOriginalEvaluation: true,
      },
    };
  }
  if (
    target.clipIndex === undefined &&
    target.source.nodes.length === 1 &&
    target.source.nodes[0]?.kind === "literal"
  ) {
    const literal = writeProjectPatternLiteral(before, files, target.patternIndex, base, edited);
    if (literal) return literal;
  }
  const edit: ProjectEdit = {
    kind: "patternNotes",
    index: target.patternIndex,
    ...(target.clipIndex === undefined ? {} : { clip: target.clipIndex }),
    operations: [...operations],
    ...(lengthBeats === undefined ? {} : { lengthBeats }),
  };
  return {
    files: appendProjectEdit(before, files, "configure", edit).files,
    source: edited.toSource(),
    fileName: projectSite.fileName,
  };
}
