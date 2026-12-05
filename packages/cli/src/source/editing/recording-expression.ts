import ts from "typescript";
import type { Project } from "@oxitone/core";
import {
  ErrorCode,
  OxitoneError,
  type AutomationRecordingTarget,
  type ParameterAutomationTarget,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { expressionAt, sourceHash, sourceProgram } from "../syntax/program.js";
import { authoringImport, authoringTypeImport, mergeImportPatches } from "../syntax/imports.js";
import { formatSourceExpression, reindentEmitted } from "../syntax/format.js";

/**
 * Emit ordinary captured Source/Lane builders for the Tracks `project` added, so recorded
 * or newly created automation remains editable in the DAW. `prefix` names the locals.
 */
export function recordingExpression(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  project: Project,
  target: AutomationRecordingTarget | ParameterAutomationTarget,
  prefix = "recording",
): Map<string, string> {
  const rank = (label: string) => (label === "default export" ? 0 : label === "return" ? 1 : 2);
  const site = [...before.projectSites].sort((a, b) => rank(a.label) - rank(b.label) || b.anchor.end - a.anchor.end)[0];
  if (!site || rank(site.label) > 1)
    throw new OxitoneError(
      ErrorCode.EditNotRepresentable,
      "Automation edits require a captured Project return or default export",
    );
  const text = files.get(site.fileName)!;
  if (sourceHash(text) !== site.anchor.sourceHash)
    throw new OxitoneError(ErrorCode.SourceChanged, "Project source changed");
  const { file, checker } = sourceProgram(site.fileName, text);
  const expression = expressionAt(file, site.anchor.start, site.anchor.end);
  const imported = authoringImport(file, checker, expression, "AutomationSource");
  const projectType = /\.[cm]?tsx?$/.test(site.fileName)
    ? authoringTypeImport(file, checker, expression, "Project")
    : undefined;
  const constructor = ts.createPrinter().printNode(ts.EmitHint.Expression, imported.expression, file);
  const assertion = projectType ? "!" : "";
  const lines: string[] = [];
  if (target.kind !== "project") {
    const owner =
      (target.kind === "busInsert"
        ? `${prefix}Project.mixerChannels[${target.index}]`
        : `${prefix}Project.channels[${target.index}]`) + assertion;
    const instance =
      target.kind === "instrument"
        ? `${owner}.instrumentInstance`
        : `${owner}.effectInstances[${target.slot}]${assertion}`;
    lines.push(`const ${prefix}Instance = ${instance};`);
  }
  const hasTempoLane = before.frame.snapshot.automation.some(
    (lane) => lane.target.entityId === project.id && lane.target.parameterId === "tempo",
  );
  let createdTempoLane = false;
  // Local variable initializers are independent source boundaries, even for many clips in one take.
  let index = 0;
  for (const track of project.tracks.filter(
    (track) => !before.frame.snapshot.tracks.some((old) => old.id === track.id),
  )) {
    const trackName = `${prefix}Track${index}`;
    lines.push(`const ${trackName} = ${prefix}Project.addTrack(${JSON.stringify(track.name)});`);
    if (track.solo) lines.push(`${trackName}.solo = true;`);
    for (const clip of project.automationClips.filter((clip) => clip.trackId === track.id)) {
      const lane = project.automationLanes.find((lane) => lane.id === clip.laneId)!;
      if (target.kind === "project") {
        if (!hasTempoLane && !createdTempoLane) {
          lines.push(`const ${prefix}Source${index} = new ${constructor}(${JSON.stringify(lane.source.toSpec())});`);
          lines.push(
            `const ${prefix}Lane${index} = ${prefix}Project.addAutomationLane({ entityId: ${prefix}Project.id, parameterId: "tempo" }, ${prefix}Source${index}, ${JSON.stringify({ playback: "playlist", combine: "replace", priority: lane.priority })});`,
          );
          createdTempoLane = true;
        } else {
          lines.push(
            `const ${prefix}Lane${index} = ${prefix}Project.automationLanes.find((lane) => lane.target.entityId === ${prefix}Project.id && lane.target.parameterId === "tempo")${assertion};`,
          );
        }
      } else {
        const parameter = `${lane.target.scope === "effectHost" ? ".host" : ""}.param(${JSON.stringify(lane.target.parameterId)})`;
        lines.push(`const ${prefix}Source${index} = new ${constructor}(${JSON.stringify(lane.source.toSpec())});`);
        lines.push(
          `const ${prefix}Lane${index} = ${prefix}Instance${parameter}.automate(${prefix}Source${index}, ${JSON.stringify({ playback: "playlist", combine: "replace", priority: lane.priority })});`,
        );
      }
      lines.push(
        `${prefix}Project.createAutomationClip(${prefix}Lane${index}, ${trackName}, ${clip.startBeat}, ${clip.durationBeats});`,
      );
      index++;
    }
  }
  const annotation = projectType
    ? `: ${ts.createPrinter().printNode(ts.EmitHint.Expression, projectType.expression, file)}`
    : "";
  const emitted = `((${prefix}Project${annotation}) => {\n${lines.join("\n")}\nreturn ${prefix}Project;\n})(${site.anchor.expression})`;
  const indent =
    text.slice(text.lastIndexOf("\n", site.anchor.start - 1) + 1, site.anchor.start).match(/^[\t ]*/)?.[0] ?? "";
  const replacement = reindentEmitted(
    site.fileName,
    formatSourceExpression(site.fileName, text, emitted, indent),
    text.includes("\r\n") ? "\r\n" : "\n",
    indent,
  );
  let result = text.slice(0, site.anchor.start) + replacement + text.slice(site.anchor.end);
  for (const patch of mergeImportPatches(file, [imported.patch, projectType?.patch])) {
    result = result.slice(0, patch.at) + patch.text + result.slice(patch.at);
  }
  const output = new Map(files);
  output.set(site.fileName, result);
  return output;
}
