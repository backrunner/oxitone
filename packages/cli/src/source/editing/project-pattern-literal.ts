import ts from "typescript";
import { Pattern } from "@oxitone/core";
import { arrangementEditSchema, projectEditSchema } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { readLiteral } from "../syntax/literals.js";
import { expressionAt, sourceProgram } from "../syntax/program.js";
import { literalOrder, patchNoteValues, patternOptions, preservesDraws } from "./literal-notes.js";
import { projectWriteSite } from "./project-site.js";

/**
 * Walk back from the evaluated Project. Only createPattern appends a Pattern
 * in this chain. A clip-local edit may detach a new Pattern, so never cross it.
 * Distinct patterns may have identical names, notes and lengths.
 */
function findLiteral(expression: ts.Expression, count: number, index: number) {
  let node = expression;
  while (ts.isCallExpression(node)) {
    const method = node.expression;
    const argument = node.arguments[0];
    if (!ts.isPropertyAccessExpression(method) || method.questionDotToken || node.questionDotToken) return;
    if (!argument || node.arguments.length !== 1) return;
    try {
      if (method.name.text === "arrange") {
        arrangementEditSchema.parse(readLiteral(argument));
      } else if (method.name.text === "configure") {
        const edit = projectEditSchema.parse(readLiteral(argument));
        if (edit.kind === "createPattern" && --count === index) {
          const fields =
            edit.placeOnNewTrack === undefined
              ? { kind: edit.kind }
              : { kind: edit.kind, placeOnNewTrack: edit.placeOnNewTrack };
          return { argument, fields };
        }
        if (edit.kind === "patternLiteral" || edit.kind === "patternNotes") {
          if (edit.clip !== undefined) return;
          if (edit.index === index) {
            if (edit.kind === "patternNotes") return;
            return { argument, fields: { kind: edit.kind, index } };
          }
        }
      } else return;
    } catch {
      // A computed argument could have observed or changed any earlier Pattern.
      return;
    }
    node = method.expression;
  }
}

/** Only whole-pattern edits can update a builder literal. Re-evaluation still
 * compares the entire song, including unrelated placements and plugin state. */
export function writeProjectPatternLiteral(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  index: number,
  base: Pattern,
  edited: Pattern,
) {
  if (!preservesDraws(base, edited)) return;
  const { site, text } = projectWriteSite(before, files);
  const { file } = sourceProgram(site.fileName, text);
  const expression = expressionAt(file, site.anchor.start, site.anchor.end);
  const literal = findLiteral(expression, before.arrangementOrder.patterns.length, index);
  if (!literal) return;
  const order = literalOrder(literal.argument, { ...literal.fields, ...patternOptions(base) });
  if (!order) return;
  const patched = patchNoteValues(text, literal.argument, order, base, edited);
  if (patched === undefined) return;
  return {
    files: new Map(files).set(site.fileName, patched),
    source: new Pattern(patternOptions(edited)).toSource(),
    fileName: site.fileName,
    summary: undefined,
  };
}
