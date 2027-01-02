import { lstat } from "node:fs/promises";
import { basename } from "node:path";
import { ErrorCode, OxitoneError, sampleDropSchema, type SampleDrop, type SampleUse } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { appendProjectEdit, expectProject, restoreProject } from "./project-edit-writer.js";
import { freezeSampleAsset } from "./sample-asset.js";

/** Decode with Rust, freeze an owned asset, then stage one reversible source edit. */
export async function prepareSampleDrop(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  root: string,
  input: SampleDrop,
  check: () => void,
) {
  const drop = sampleDropSchema.parse(input);
  let sample: SampleUse["sample"];
  if (drop.source.kind === "project") sample = drop.source.index;
  else {
    const path = drop.source.path;
    const { size } = await lstat(path);
    if (size > 256 * 1024 * 1024)
      throw new OxitoneError(ErrorCode.AssetUnavailable, "Choose a regular audio file up to 256 MiB");
    sample = await freezeSampleAsset(before, root, path, check);
    if (drop.destination.kind === "arrangement" && drop.destination.track === undefined)
      drop.destination.name ??= basename(path);
  }
  check();
  const edit: SampleUse = { sample, destination: drop.destination };
  const project = restoreProject(before);
  project.useSample(edit);
  return { files: appendProjectEdit(before, files, "useSample", edit).files, expected: expectProject(project) };
}
