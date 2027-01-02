import { resolve } from "node:path";
import { statSync } from "node:fs";
import { lstat } from "node:fs/promises";
import { exportMidi, renderAudio } from "@oxitone/native";
import { ErrorCode, OxitoneError, type PreviewSnapshotFrame, type RenderOptions } from "@oxitone/protocol";
import type { PreviewRunner } from "./preview/runner.js";
import { resolveRenderTrack } from "./render-track.js";
import { withProjectEngine } from "./source/document/project-validate.js";
import { assertSourceProjectCompatibility } from "./source/files/project-compatibility.js";
import { resolveSourceProject } from "./source/files/project-config.js";
import { isOxi } from "./source/archive/format.js";
import { withSourceDirectory } from "./source/archive/session.js";

// Only explicitly named source files and .oxi archives opt into executing user code. Portable
// directories and JSON snapshots always stay on the data-only loader.
export function isSourceEntry(input: string): boolean {
  return (
    (isOxi(input) || /\.(?:m?[jt]s|tsx)$/.test(input)) && !statSync(input, { throwIfNoEntry: false })?.isDirectory()
  );
}

async function evaluateEntry(input: string): Promise<PreviewSnapshotFrame> {
  const source = await resolveSourceProject(input);
  assertSourceProjectCompatibility(source.projectRoot, source.config);
  const { PreviewRunner } = await import("./preview/runner.js");
  let runner: PreviewRunner | undefined;
  try {
    return await new Promise<PreviewSnapshotFrame>((accept, reject) => {
      runner = new PreviewRunner(
        source.entry,
        (frame) => {
          if (frame.type === "snapshot") accept(frame);
          if (frame.type === "diagnostic") reject(new OxitoneError(ErrorCode.DraftInvalid, frame.message));
        },
        { watch: false, debounceMs: 0, assetBaseDir: source.projectRoot },
      );
      runner.start().catch(reject);
    });
  } finally {
    await runner?.close();
  }
}

export async function checkExportDestination(input: string, path: string): Promise<void> {
  if (isOxi(path))
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      "Choose an audio or MIDI file. The .oxi extension is reserved for source projects.",
    );
  if (resolve(input) === resolve(path))
    throw new OxitoneError(ErrorCode.InvalidProject, "Choose an output file different from the source entry");
  const target = await lstat(path).catch((error: NodeJS.ErrnoException) => {
    if (error.code !== "ENOENT") throw error;
    return undefined;
  });
  if (target?.isSymbolicLink() || (target?.isFile() && target.nlink !== 1))
    throw new OxitoneError(ErrorCode.InvalidProject, "Choose a regular output file without links");
}

export async function exportSource(input: string, output: RenderOptions | { midi: string }): Promise<void> {
  if (isOxi(input)) return withSourceDirectory(input, (root) => exportSource(root, output));
  const frame = await evaluateEntry(input);
  const report = withProjectEngine(frame, (engine) =>
    "midi" in output
      ? exportMidi(engine, frame.snapshot, { path: output.midi })
      : renderAudio(engine, frame.snapshot, {
          ...resolveRenderTrack(frame.snapshot, output),
          assetBaseDir: frame.assetBaseDir,
        }),
  );
  console.log(JSON.stringify(report, null, 2));
}
