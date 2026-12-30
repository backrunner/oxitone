import ts from "typescript";
import { projectEditSchema, type ProjectEdit } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import type { SourceSite } from "../plugins/project-instrument.js";
import { hasComments, readLiteral } from "../syntax/literals.js";
import { expressionAt, sourceHash, sourceProgram } from "../syntax/program.js";
import { trySelectProjectSite } from "./project-site.js";
import { patchLiterals, staticFields, type ScalarPatch } from "./literal-patches.js";

type ScalarEdit = Extract<ProjectEdit, { kind: "tempo" | "channel" | "bus" }>;

function captured(site: SourceSite, node: ts.Expression): boolean {
  return (
    site.fileName === node.getSourceFile().fileName &&
    site.anchor.start === node.getStart() &&
    site.anchor.end === node.end
  );
}

/** Follow only known declarative calls. A later override must remain the effective edit site. */
function projectBinding(expression: ts.Expression, edit: ScalarEdit) {
  let root = expression;
  while (ts.isCallExpression(root)) {
    const method = root.expression;
    const argument = root.arguments[0];
    if (!ts.isPropertyAccessExpression(method) || !argument || root.arguments.length !== 1) return;
    if (method.name.text === "configure") {
      try {
        const earlier = projectEditSchema.parse(readLiteral(argument));
        if (edit.kind === "tempo") {
          if (earlier.kind === "tempo" || earlier.kind === "tempoMap") return;
        } else if (
          earlier.kind === edit.kind &&
          earlier.index === edit.index &&
          Object.keys(edit.values).some((key) => Object.hasOwn(earlier.values, key))
        )
          return;
      } catch {
        return;
      }
    } else if (method.name.text !== "arrange") return;
    root = method.expression;
  }
  return ts.isIdentifier(root) ? root : undefined;
}

function localConst(expression: ts.Expression) {
  const declaration = expression.parent;
  if (!ts.isVariableDeclaration(declaration) || !ts.isIdentifier(declaration.name)) return;
  const list = declaration.parent;
  if (
    ts.isVariableDeclarationList(list) &&
    list.flags & ts.NodeFlags.Const &&
    ts.isVariableStatement(list.parent) &&
    !list.parent.modifiers?.length
  )
    return declaration.name;
}

/** Reject aliases and reads of intermediate values which could make other music depend on the edit. */
function onlyUses(file: ts.SourceFile, name: ts.Identifier, allowed: (node: ts.Identifier) => boolean): boolean {
  const unsafe = (node: ts.Node): boolean =>
    (ts.isIdentifier(node) && (node.text === "eval" || (node.text === name.text && node !== name && !allowed(node)))) ||
    ts.forEachChild(node, unsafe) === true;
  return !unsafe(file);
}

/** Only the SDK's project.addTrack(...).use(channel) binds an output without reading its mix. */
function trackOutput(node: ts.Identifier, project: ts.Expression): boolean {
  const call = node.parent;
  if (!ts.isCallExpression(call) || call.arguments.length !== 1 || call.arguments[0] !== node) return false;
  const use = call.expression;
  if (!ts.isPropertyAccessExpression(use) || use.name.text !== "use") return false;
  const track = use.expression;
  if (!ts.isCallExpression(track) || !ts.isPropertyAccessExpression(track.expression)) return false;
  const add = track.expression;
  return (
    add.name.text === "addTrack" &&
    ts.isIdentifier(add.expression) &&
    ts.isIdentifier(project) &&
    add.expression.text === project.text
  );
}

function channelPatches(
  before: ProjectEvaluation,
  edit: Exclude<ScalarEdit, { kind: "tempo" }>,
  call: ts.CallExpression,
  options: ts.ObjectLiteralExpression,
): ScalarPatch[] | undefined {
  const kind = edit.kind === "channel" ? "channels" : "mixerChannels";
  const id = before.arrangementOrder[kind][edit.index];
  if (!before.effectOwnerSites.some((site) => site.owner === id && captured(site, call))) return;
  const owner = before.frame.snapshot[kind].find((item) => item.id === id);
  const name = localConst(call);
  const method = call.expression;
  if (!owner || !name || !ts.isPropertyAccessExpression(method)) return;
  if (
    !onlyUses(call.getSourceFile(), name, (node) => {
      const parent = node.parent;
      return (
        (edit.kind === "channel" && trackOutput(node, method.expression)) ||
        (ts.isPropertyAccessExpression(parent) && parent.expression === node && parent.name.text === "id")
      );
    })
  )
    return;
  const fields = staticFields(options);
  if (!fields) return;
  const patches: ScalarPatch[] = [];
  for (const [key, value] of Object.entries(edit.values)) {
    if (value === undefined) continue;
    const field = edit.kind === "bus" && key === "pan" ? "balance" : key;
    const node = fields.get(field);
    if (!node || hasComments(node.getText())) return;
    try {
      if (readLiteral(node) !== Reflect.get(owner, field)) return;
    } catch {
      return;
    }
    patches.push({ node, value });
  }
  return patches;
}

/** Patch explicit literals in simple builders. More general programs use the final Project boundary. */
export function writeProjectScalars(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  edit: ProjectEdit,
): Map<string, string> | undefined {
  if (edit.kind !== "tempo" && edit.kind !== "channel" && edit.kind !== "bus") return;
  const site = trySelectProjectSite(before);
  if (!site || site.shorthandProject || site.appendBinding) return;
  const text = files.get(site.fileName);
  if (!text || sourceHash(text) !== site.anchor.sourceHash) return;
  const { file, checker } = sourceProgram(site.fileName, text);
  const binding = projectBinding(expressionAt(file, site.anchor.start, site.anchor.end), edit);
  if (!binding) return;
  const declaration = checker.getSymbolAtLocation(binding)?.valueDeclaration;
  if (!declaration || !ts.isVariableDeclaration(declaration)) return;
  const init = declaration.initializer;
  if (!init || !ts.isNewExpression(init) || !before.projectSites.some((s) => captured(s, init))) return;
  const name = localConst(init);
  if (!name) return;
  let patches: ScalarPatch[] | undefined;
  let tempos = 0;
  const simple = onlyUses(file, name, (node) => {
    if (node === binding) return true;
    const access = node.parent;
    if (!ts.isPropertyAccessExpression(access) || access.expression !== node) return false;
    const call = access.parent;
    if (!ts.isCallExpression(call) || call.expression !== access || call.questionDotToken) return false;
    const method = access.name.text;
    const argument = call.arguments[0];
    if (method === "setTempo" && edit.kind === "tempo") {
      if (++tempos > 1 || !argument || call.arguments.length !== 1 || !ts.isNumericLiteral(argument)) return false;
      if (!ts.isExpressionStatement(call.parent) || !before.projectSites.some((s) => captured(s, call))) return false;
      if (Number(argument.text) !== before.frame.snapshot.tempoMap[0]?.bpm) return false;
      patches = [{ node: argument, value: edit.bpm }];
    } else if (
      edit.kind !== "tempo" &&
      method === (edit.kind === "channel" ? "addChannel" : "addMixerChannel") &&
      argument &&
      ts.isObjectLiteralExpression(argument)
    ) {
      patches ??= channelPatches(before, edit, call, argument);
    }
    return ["setTempo", "addChannel", "addMixerChannel", "addTrack", "addMarker", "setTimeSignature"].includes(method);
  });
  if (!simple || !patches?.length) return;
  return new Map(files).set(site.fileName, patchLiterals(text, patches));
}
