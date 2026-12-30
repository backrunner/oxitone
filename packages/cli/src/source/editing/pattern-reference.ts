import ts from "typescript";
import type { EvaluatedSite, ProjectEvaluation } from "../eval/project-evaluation.js";
import { expressionAt, sourceProgram } from "../syntax/program.js";
import { writeLiteralPatternEdit } from "./materialize.js";
import { writePatternEdit, type PatternWriteRequest, type PatternWriteResult } from "./pattern-writer.js";

/**
 * A single local use of a private literal can be edited where the notes are written.
 * Placement count alone is insufficient: a definition may also be exported, inspected
 * by a helper, or used to derive a different pattern.
 */
function privateInitializer(before: ProjectEvaluation, site: EvaluatedSite, text: string) {
  if (
    site.scope !== "reference" ||
    site.placements.length !== 1 ||
    site.source.nodes.length !== 1 ||
    site.source.nodes[0]?.kind !== "literal"
  )
    return;
  const { file, checker } = sourceProgram(site.fileName, text);
  const reference = expressionAt(file, site.anchor.start, site.anchor.end);
  if (!ts.isIdentifier(reference)) return;
  const declarations = checker.getSymbolAtLocation(reference)?.declarations;
  const declaration = declarations?.length === 1 ? declarations[0] : undefined;
  if (!declaration || !ts.isVariableDeclaration(declaration) || !ts.isIdentifier(declaration.name)) return;
  const list = declaration.parent;
  const initializer = declaration.initializer;
  if (
    !initializer ||
    !ts.isNewExpression(initializer) ||
    !ts.isVariableDeclarationList(list) ||
    !(list.flags & ts.NodeFlags.Const) ||
    !ts.isVariableStatement(list.parent) ||
    list.parent.modifiers?.some((modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword)
  )
    return;
  // Count shorthand properties and export specifiers too, even when their symbol is an alias.
  const anotherUse = (node: ts.Node): boolean =>
    (ts.isIdentifier(node) &&
      (node.text === "eval" || (node.text === reference.text && node !== reference && node !== declaration.name))) ||
    ts.forEachChild(node, anotherUse) === true;
  if (anotherUse(file)) return;
  return before.sites.find(
    (other) =>
      other.scope === "definition" &&
      other.fileName === site.fileName &&
      other.invocations === 1 &&
      other.patternId === site.patternId &&
      other.placements.length === 1 &&
      other.placements[0] === site.placements[0] &&
      other.anchor.start === initializer.getStart(file) &&
      other.anchor.end === initializer.end,
  );
}

export function writeSiteEdit(
  before: ProjectEvaluation,
  site: EvaluatedSite,
  request: PatternWriteRequest,
): PatternWriteResult {
  const definition = privateInitializer(before, site, request.text);
  const literal = definition ? { ...request, anchor: definition.anchor, source: definition.source } : request;
  // Computed notes, structural edits that would erase comments, and shared values stay at the reference.
  return writeLiteralPatternEdit(literal) ?? writePatternEdit(request);
}
