import ts from "typescript";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import type { SourceSite } from "../plugins/project-instrument.js";
import { expressionAt, sourceHash, sourceProgram } from "../syntax/program.js";

function resultProperty(site: SourceSite, text: string): SourceSite | undefined {
  const { file } = sourceProgram(site.fileName, text);
  let value = expressionAt(file, site.anchor.start, site.anchor.end);
  while (ts.isParenthesizedExpression(value) || ts.isAsExpression(value) || ts.isSatisfiesExpression(value))
    value = value.expression;
  if (!ts.isObjectLiteralExpression(value)) return;
  // A later spread, computed property or accessor can override an earlier project.
  for (const member of [...value.properties].reverse()) {
    if (!member.name || ts.isComputedPropertyName(member.name)) return;
    if (!(ts.isIdentifier(member.name) || ts.isStringLiteral(member.name)) || member.name.text !== "project") continue;
    const shorthandProject = ts.isShorthandPropertyAssignment(member);
    const expression = shorthandProject
      ? member.name
      : ts.isPropertyAssignment(member)
        ? member.initializer
        : undefined;
    if (!expression) return;
    return {
      ...site,
      shorthandProject,
      anchor: {
        ...site.anchor,
        start: expression.getStart(file),
        end: expression.end,
        expression: expression.getText(file),
      },
    };
  }
}

/** A live export can be initialized long before its tracks exist. Edit only after module setup. */
function liveExport(entry: string, text: string, name: string, direct: SourceSite[]): SourceSite | undefined {
  const { file } = sourceProgram(entry, text);
  let binding: ts.Identifier | undefined;
  for (const statement of file.statements) {
    if (ts.isVariableStatement(statement) && statement.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword)) {
      for (const item of statement.declarationList.declarations)
        if (ts.isIdentifier(item.name) && item.name.text === name) binding = item.name;
    } else if (
      ts.isExportDeclaration(statement) &&
      !statement.moduleSpecifier &&
      !statement.isTypeOnly &&
      statement.exportClause &&
      ts.isNamedExports(statement.exportClause)
    ) {
      const item = statement.exportClause.elements.find((element) => !element.isTypeOnly && element.name.text === name);
      const local = item?.propertyName ?? item?.name;
      if (local && ts.isIdentifier(local)) binding = local;
    }
  }
  if (!binding) return;
  const last = file.statements.at(-1);
  if (last && ts.isExpressionStatement(last)) {
    const end = direct.find(
      (site) =>
        site.fileName === entry &&
        site.anchor.start === last.expression.getStart(file) &&
        site.anchor.end === last.expression.end,
    );
    if (end) return { ...end, label: "live export" };
  }
  return {
    fileName: entry,
    handle: "live export",
    label: "live export",
    scope: "reference",
    appendBinding: binding.getText(file),
    anchor: {
      sourceHash: sourceHash(text),
      start: binding.getStart(file),
      end: binding.end,
      expression: binding.getText(file),
    },
  };
}

/** Prefer the entry module's result over helpers that happened to return the same object. */
export function projectBoundaries(
  entry: string,
  files: ReadonlyMap<string, string>,
  sites: SourceSite[],
  captures: string[],
  results: string[],
  projectExport?: string,
): SourceSite[] {
  const byHandle = new Map(sites.map((site) => [site.handle, site]));
  const direct = captures.map((key) => byHandle.get(key)!);
  const wrapped = results.flatMap((key) => {
    const site = byHandle.get(key)!;
    if (site.label !== "return" && site.label !== "default export") return [];
    const property = resultProperty(site, files.get(site.fileName)!);
    return property ? [property] : [];
  });
  const rank = (site: SourceSite) => (site.fileName !== entry ? 0 : site.label === "default export" ? 2 : 1);
  const ordered = [...direct, ...wrapped].sort((a, b) => rank(a) - rank(b));
  if (projectExport && !ordered.some((site) => site.fileName === entry && site.label === "default export")) {
    const binding = liveExport(entry, files.get(entry)!, projectExport, direct);
    if (binding) ordered.push(binding);
  }
  return ordered;
}

/**
 * Pick the outermost captured final Project boundary using runtime evaluation order.
 * An imported default export can be evaluated before the entry factory returns.
 * The outer return must win even if the inner module also exported that Project.
 */
export function trySelectProjectSite(before: ProjectEvaluation): SourceSite | undefined {
  return before.projectSites
    .filter((site) => site.label === "default export" || site.label === "return" || site.label === "live export")
    .at(-1);
}

export function selectProjectSite(before: ProjectEvaluation): SourceSite {
  const site = trySelectProjectSite(before);
  if (!site)
    throw new OxitoneError(
      ErrorCode.EditNotRepresentable,
      "Editing requires a captured Project return or a writable export",
    );
  return site;
}

/** Prepare an editable expression for a live binding or shorthand property only in the candidate text. */
export function projectWriteSite(before: ProjectEvaluation, files: ReadonlyMap<string, string>) {
  const site = selectProjectSite(before);
  const text = files.get(site.fileName)!;
  if (sourceHash(text) !== site.anchor.sourceHash)
    throw new OxitoneError(ErrorCode.SourceChanged, "Project source changed");
  if (site.appendBinding) {
    const newline = text.includes("\r\n") ? "\r\n" : "\n";
    const prefix = text + (text.endsWith("\n") ? "" : newline) + (text.trimEnd().endsWith(";") ? "" : ";");
    const expanded = prefix + site.appendBinding + ";" + newline;
    const anchor = {
      ...site.anchor,
      sourceHash: sourceHash(expanded),
      start: prefix.length,
      end: prefix.length + site.appendBinding.length,
    };
    return { site: { ...site, anchor }, text: expanded };
  }
  if (!site.shorthandProject) return { site, text };
  const prefix = "project: ";
  const { start, end } = site.anchor;
  const expanded = text.slice(0, start) + prefix + text.slice(start);
  return {
    text: expanded,
    site: {
      ...site,
      anchor: {
        ...site.anchor,
        sourceHash: sourceHash(expanded),
        start: start + prefix.length,
        end: end + prefix.length,
      },
    },
  };
}
