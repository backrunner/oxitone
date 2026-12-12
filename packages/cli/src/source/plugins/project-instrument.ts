import ts from "typescript";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { sourceHash, sourceProgram } from "../syntax/program.js";
import type { ExpressionAnchor } from "../editing/pattern-writer.js";
import { captureImport, captureSpecifier } from "./project-capture-module.js";

export interface SourceSite {
  handle: string;
  fileName: string;
  anchor: ExpressionAnchor;
  label: string;
  scope: "definition" | "reference";
  shorthandProject?: boolean;
  appendBinding?: string;
}

interface AnalyzedEntry {
  readonly start: number;
  readonly end: number;
  readonly label: string;
  readonly scope: SourceSite["scope"];
}

interface AnalyzedSource {
  readonly hash: string;
  readonly binding: string;
  readonly importAt: number;
  readonly entries: readonly AnalyzedEntry[];
}

const MAX_ANALYZED_CACHE = 256;
const analyzedCache = new Map<string, AnalyzedSource>();

function analyzeProjectSource(fileName: string, text: string): AnalyzedSource {
  const hash = sourceHash(text);
  const cacheKey = `${fileName}\0${hash}`;
  const cached = analyzedCache.get(cacheKey);
  if (cached) {
    analyzedCache.delete(cacheKey);
    analyzedCache.set(cacheKey, cached);
    return cached;
  }
  const { file } = sourceProgram(fileName, text);
  const imported = captureImport(file, "");
  const entries: AnalyzedEntry[] = [];
  const seen = new Set<string>();
  const add = (expression: ts.Expression, label: string, scope: SourceSite["scope"]) => {
    // Primitive literals cannot identify an authoring object. Dense plugin state must not
    // spend the object-boundary budget on thousands of individual numeric parameters.
    if (
      ts.isStringLiteralLike(expression) ||
      ts.isNumericLiteral(expression) ||
      ts.isBigIntLiteral(expression) ||
      [ts.SyntaxKind.TrueKeyword, ts.SyntaxKind.FalseKeyword, ts.SyntaxKind.NullKeyword].includes(expression.kind)
    )
      return;
    // Functions are not Pattern values, and wrapping anonymous definitions alters inferred names.
    if (ts.isArrowFunction(expression) || ts.isFunctionExpression(expression) || ts.isClassExpression(expression))
      return;
    const start = expression.getStart(file),
      end = expression.end;
    const spanKey = `${start}:${end}`;
    if (seen.has(spanKey)) return;
    seen.add(spanKey);
    entries.push({ start, end, label, scope });
  };
  const visit = (node: ts.Node): void => {
    let expression: ts.Expression | undefined;
    let label = "reference",
      scope: SourceSite["scope"] = "reference";
    if (ts.isVariableDeclaration(node) && node.initializer && ts.isIdentifier(node.name)) {
      expression = node.initializer;
      label = node.name.text;
      scope = "definition";
    } else if (ts.isReturnStatement(node)) {
      expression = node.expression;
      label = "return";
    } else if (ts.isArrowFunction(node) && !ts.isBlock(node.body)) {
      expression = node.body;
      label = "return";
    } else if (ts.isPropertyAssignment(node)) {
      expression = node.initializer;
      label = node.name.getText(file).slice(0, 120);
    } else if (ts.isExpressionStatement(node) && !ts.isStringLiteral(node.expression)) {
      expression = node.expression;
      label = "statement";
    } else if (ts.isExportAssignment(node) && !node.isExportEquals) {
      expression = node.expression;
      label = "default export";
    } else if (ts.isArrayLiteralExpression(node)) {
      for (const item of node.elements)
        if (!ts.isSpreadElement(item) && !ts.isOmittedExpression(item)) add(item, "array item", "reference");
    } else if (ts.isCallExpression(node) || ts.isNewExpression(node)) {
      // Arguments are isolated local use sites, even when the factory implementation lives in npm.
      for (const arg of node.arguments ?? [])
        if (!ts.isSpreadElement(arg)) add(arg, node.expression.getText(file).slice(0, 120), "reference");
    }
    if (expression) add(expression, label, scope);
    ts.forEachChild(node, visit);
  };
  visit(file);
  const analyzed: AnalyzedSource = { hash, binding: imported.binding, importAt: imported.at, entries };
  if (analyzedCache.size >= MAX_ANALYZED_CACHE) {
    const oldest = analyzedCache.keys().next().value;
    if (oldest !== undefined) analyzedCache.delete(oldest);
  }
  analyzedCache.set(cacheKey, analyzed);
  return analyzed;
}

/** Only complete value boundaries: never wrap callees, receivers, lvalues, optional chains or direct eval. */
export function instrumentProjectSource(
  fileName: string,
  text: string,
  key: string,
  offset: number,
): { text: string; sites: SourceSite[] } {
  const analyzed = analyzeProjectSource(fileName, text);
  if (offset + analyzed.entries.length > 4096)
    throw new OxitoneError(ErrorCode.BudgetExceeded, "project exceeds 4096 source boundaries");
  const sites: SourceSite[] = [];
  const patches: { at: number; text: string; close: boolean }[] = [];
  for (let i = 0; i < analyzed.entries.length; i++) {
    const entry = analyzed.entries[i]!;
    const handle = String(offset + i);
    sites.push({
      handle,
      fileName,
      anchor: {
        sourceHash: analyzed.hash,
        start: entry.start,
        end: entry.end,
        expression: text.slice(entry.start, entry.end),
      },
      label: entry.label,
      scope: entry.scope,
    });
    patches.push(
      { at: entry.start, text: `${analyzed.binding}(${JSON.stringify(handle)},(`, close: false },
      { at: entry.end, text: "))", close: true },
    );
  }
  if (sites.length) {
    patches.push({
      at: analyzed.importAt,
      text: `\nimport { capture as ${analyzed.binding} } from ${JSON.stringify(captureSpecifier(key))};\n`,
      close: false,
    });
  }
  // Compute the file hash once; AST anchors are independently checked again before any write.
  patches.sort((a, b) => b.at - a.at || Number(a.close) - Number(b.close));
  let result = text;
  for (const patch of patches) result = result.slice(0, patch.at) + patch.text + result.slice(patch.at);
  return { text: result, sites };
}
