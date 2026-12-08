import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import type { SourceSite } from "../plugins/project-instrument.js";

/**
 * Pick the outermost captured final Project boundary using runtime evaluation order.
 * Inner helper returns finish before the exported entry's return/default export, so
 * the last capture of the highest rank always targets the true entry expression.
 */
export function trySelectProjectSite(before: ProjectEvaluation): SourceSite | undefined {
  const candidates = before.projectSites.filter((site) => site.label === "default export" || site.label === "return");
  for (let i = candidates.length - 1; i >= 0; i--) {
    if (candidates[i]!.label === "default export") return candidates[i];
  }
  return candidates.at(-1);
}

export function selectProjectSite(
  before: ProjectEvaluation,
  message = "Editing requires a captured Project return or default export",
): SourceSite {
  const site = trySelectProjectSite(before);
  if (!site) throw new OxitoneError(ErrorCode.EditNotRepresentable, message);
  return site;
}
