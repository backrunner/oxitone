import { lstat, mkdir, realpath } from "node:fs/promises";
import { join, relative, resolve } from "node:path";
import { cacheSample } from "@oxitone/native";
import { ErrorCode, OxitoneError, type SampleRef } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";

/** Copy decoded audio into the project's content-addressed `assets/samples` folder. */
export async function freezeSampleAsset(
  before: ProjectEvaluation,
  root: string,
  path: string,
  check: () => void,
): Promise<Omit<SampleRef, "id">> {
  const stat = await lstat(path);
  if (!stat.isFile()) throw new OxitoneError(ErrorCode.AssetUnavailable, "Choose a regular audio file");
  let directory = await realpath(root);
  for (const part of ["assets", "samples"]) {
    directory = join(directory, part);
    await mkdir(directory).catch((error: NodeJS.ErrnoException) => {
      if (error.code !== "EEXIST") throw error;
    });
    if (!(await lstat(directory)).isDirectory())
      throw new OxitoneError(ErrorCode.AssetUnavailable, "Sample asset directories cannot contain symlinks");
  }
  check();
  const cached = cacheSample(path, directory);
  const after = await lstat(path);
  if (stat.ino !== after.ino || stat.size !== after.size || stat.mtimeMs !== after.mtimeMs)
    throw new OxitoneError(ErrorCode.SourceChanged, "Sample changed during import; try again");
  return {
    assetUri: relative(await realpath(resolve(before.frame.assetBaseDir ?? root)), cached.path).replaceAll("\\", "/"),
    sha256: cached.sha256,
    format: "wav",
    sampleRate: cached.sampleRate,
    channels: cached.channels,
    frames: cached.frames,
    provenance: cached.provenance,
  };
}
