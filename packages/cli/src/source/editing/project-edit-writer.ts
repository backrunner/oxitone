import ts from "typescript";
import { realpathSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import { Project } from "@oxitone/core";
import {
  arrangementEditSchema,
  canonicalEncode,
  ErrorCode,
  OxitoneError,
  projectEditSchema,
  type ArrangementEdit,
  type ProjectEdit,
  type ProjectSnapshot,
  type RegisterPluginOptions,
  type RegisterVst3Options,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { formatSourceExpression, reindentEmitted } from "../syntax/format.js";
import { hasComments, readLiteral } from "../syntax/literals.js";
import { expressionAt, sourceHash, sourceProgram } from "../syntax/program.js";

export type BuilderOrder = ProjectEvaluation["arrangementOrder"];
/** A candidate's canonical snapshot plus the builder order its re-evaluated source must reproduce. */
export interface ExpectedProject {
  snapshot: ProjectSnapshot;
  order: BuilderOrder;
}
/** Mirrors the evaluation worker's projection; canonical snapshots sort IDs, builders keep creation order. */
export function expectProject(project: Project): ExpectedProject {
  const ids = (items: readonly { id: string }[]) => items.map((item) => item.id);
  return {
    snapshot: project.snapshot(),
    order: {
      patterns: ids(project.patterns),
      tracks: ids(project.tracks),
      channels: ids(project.channels),
      mixerChannels: ids(project.mixerChannels),
      samples: ids(project.samples),
      automation: ids(project.automationLanes),
      patternClips: ids(project.tracks.flatMap((track) => track.clips)),
      sampleClips: ids(project.sampleClips),
      automationClips: ids(project.automationClips),
    },
  };
}

/** Restore authoring order, which can differ from the canonical snapshot's ID order. */
export function restoreProject(before: ProjectEvaluation): Project {
  const snapshot = structuredClone(before.frame.snapshot);
  for (const key of [
    "patterns",
    "tracks",
    "channels",
    "mixerChannels",
    "samples",
    "automation",
    "patternClips",
    "sampleClips",
    "automationClips",
  ] as const) {
    snapshot[key]?.sort(
      (a, b) => before.arrangementOrder[key].indexOf(a.id) - before.arrangementOrder[key].indexOf(b.id),
    );
  }
  return Project.fromSnapshot(snapshot);
}

/** Preserve imports/exports and evaluate the original final Project expression exactly once. */
export function appendProjectEdit(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  method: "arrange" | "configure" | "importAudio" | "importGenerated" | "useSample",
  edit: unknown,
  registration?: RegisterPluginOptions | RegisterVst3Options,
): { files: Map<string, string>; registration?: RegisterPluginOptions; vst3Registration?: RegisterVst3Options } {
  const rank = (label: string) => (label === "default export" ? 0 : label === "return" ? 1 : 2);
  const site = [...before.projectSites].sort((a, b) => rank(a.label) - rank(b.label) || b.anchor.end - a.anchor.end)[0];
  if (!site || rank(site.label) > 1)
    throw new OxitoneError(
      ErrorCode.EditNotRepresentable,
      "Editing requires a captured Project return or default export",
    );
  const text = files.get(site.fileName)!;
  if (sourceHash(text) !== site.anchor.sourceHash)
    throw new OxitoneError(ErrorCode.SourceChanged, "Project source changed");
  const expression = expressionAt(sourceProgram(site.fileName, text).file, site.anchor.start, site.anchor.end);
  const newline = text.includes("\r\n") ? "\r\n" : "\n";
  let base = site.anchor.expression;
  if (
    !registration &&
    (method === "arrange" || method === "configure") &&
    ts.isCallExpression(expression) &&
    ts.isPropertyAccessExpression(expression.expression) &&
    expression.expression.name.text === method &&
    !expression.questionDotToken &&
    !expression.expression.questionDotToken &&
    expression.arguments.length === 1 &&
    !hasComments(text.slice(expression.expression.expression.end, expression.end))
  ) {
    // Literal objects only: don't remove comments, evaluation or computed values from authored calls.
    try {
      const previous =
        method === "configure"
          ? projectEditSchema.parse(readLiteral(expression.arguments[0]!))
          : arrangementEditSchema.parse(readLiteral(expression.arguments[0]!));
      const next = method === "configure" ? projectEditSchema.parse(edit) : arrangementEditSchema.parse(edit);
      if (scalarTarget(previous) !== undefined && scalarTarget(previous) === scalarTarget(next)) {
        let merged =
          "values" in previous && "values" in next
            ? { ...next, values: { ...previous.values, ...next.values } }
            : "kind" in previous && "kind" in next && previous.kind === "track" && next.kind === "track"
              ? {
                  ...next,
                  enabled: next.enabled ?? previous.enabled,
                  mute: next.mute ?? previous.mute,
                  solo: next.solo ?? previous.solo,
                }
              : next;
        if ("kind" in previous && "kind" in next && previous.kind === "effectOrder" && next.kind === "effectOrder") {
          if (previous.order.length !== next.order.length) throw new Error("chain size changed");
          merged = { ...next, order: next.order.map((index) => previous.order[index]!) };
        }
        let receiver: ts.Expression = expression.expression.expression;
        while (ts.isParenthesizedExpression(receiver) && receiver.getText() === `(${receiver.expression.getText()})`)
          receiver = receiver.expression;
        base = receiver.getText();
        edit = merged;
      }
    } catch {
      /* Preserve unrecognized authored expressions. */
    }
  }
  let evaluatedRegistration: RegisterPluginOptions | undefined;
  let vst3Registration: RegisterVst3Options | undefined;
  if (registration && "registrationVersion" in registration) {
    vst3Registration = registration;
    base = `(${base}).withVst3Registration(${JSON.stringify(registration)})`;
  } else if (registration) {
    const { libraryPath, ...metadata } = registration;
    const path = relative(dirname(site.fileName), libraryPath);
    base = `(${base}).withPluginRegistration({ ...${JSON.stringify(metadata, null, 2)}, libraryPath: import.meta.dirname + ${JSON.stringify("/" + path)} })`;
    // The evaluator imports the site module through its real path, so the
    // frame's registration resolves libraryPath from the canonicalized
    // directory — mirror that here or frame comparison sees a symlinked
    // vs. resolved prefix mismatch (e.g. /var vs. /private/var on macOS).
    evaluatedRegistration = {
      ...registration,
      libraryPath: resolve(realpathSync(dirname(site.fileName)), path),
    };
  }
  const indent =
    text.slice(text.lastIndexOf("\n", site.anchor.start - 1) + 1, site.anchor.start).match(/^[\t ]*/)?.[0] ?? "";
  const replacement = reindentEmitted(
    site.fileName,
    formatSourceExpression(site.fileName, text, `(${base}).${method}(${JSON.stringify(edit)})`, indent),
    newline,
    indent,
  );
  const candidate = new Map(files);
  candidate.set(site.fileName, text.slice(0, site.anchor.start) + replacement + text.slice(site.anchor.end));
  return {
    files: candidate,
    ...(evaluatedRegistration ? { registration: evaluatedRegistration } : {}),
    ...(vst3Registration ? { vst3Registration } : {}),
  };
}
function scalarTarget(edit: ProjectEdit | ArrangementEdit): string | undefined {
  if ("action" in edit)
    return ["resize", "fitSample", "enable"].includes(edit.action) && "clip" in edit
      ? `${edit.kind}/${edit.action}/${edit.resource}/${edit.clip}`
      : undefined;
  if (edit.kind === "tempo") return "tempo";
  if (edit.kind === "effectOrder") return `${edit.kind}/${edit.owner}/${edit.index}`;
  if (edit.kind === "channel" || edit.kind === "bus" || edit.kind === "track") return `${edit.kind}/${edit.index}`;
  return undefined;
}
export function writeProjectEdit(before: ProjectEvaluation, files: ReadonlyMap<string, string>, edit: ProjectEdit) {
  const project = restoreProject(before);
  const original = project.snapshot();
  project.configure(edit);
  const expected = expectProject(project);
  if (canonicalEncode({ ...original, revision: 0 }) === canonicalEncode({ ...expected.snapshot, revision: 0 }))
    return undefined;
  return { files: appendProjectEdit(before, files, "configure", edit).files, expected };
}
