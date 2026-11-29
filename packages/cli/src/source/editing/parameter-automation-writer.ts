import type { ParameterAutomationEdit } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { expectProject, restoreProject } from "./project-edit-writer.js";
import { recordingExpression } from "./recording-expression.js";

/** Apply "Create automation clip" to the restored Project and emit captured builders, so the
 * new lane keeps an editable source site; the Project result is the expected candidate. */
export function writeParameterAutomation(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  edit: ParameterAutomationEdit,
) {
  const project = restoreProject(before);
  project.automateParameter(edit);
  return {
    files: recordingExpression(before, files, project, edit.target, "automation"),
    expected: expectProject(project),
  };
}
