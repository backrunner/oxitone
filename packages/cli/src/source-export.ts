import { resolve } from "node:path";
import { exportMidi, renderAudio } from "@oxitone/native";
import { ErrorCode, OxitoneError, type PreviewSnapshotFrame, type RenderOptions } from "@oxitone/protocol";
import type { PreviewRunner } from "./preview/runner.js";
import { withProjectEngine } from "./source/document/project-validate.js";
import { assertSourceProjectCompatibility } from "./source/files/project-compatibility.js";
import { resolveSourceProject } from "./source/files/project-config.js";

// Only explicitly named source files opt into executing user code. Portable
// directories and JSON snapshots always stay on the data-only loader.
export function isSourceEntry(input: string): boolean {
  return /\.(?:m?[jt]s|tsx)$/.test(input);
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

export async function exportSource(input: string, output: RenderOptions | { midi: string }): Promise<void> {
  const path = "midi" in output ? output.midi : output.path;
  if (resolve(input) === resolve(path))
    throw new OxitoneError(ErrorCode.InvalidProject, "Choose an output file different from the source entry");
  const frame = await evaluateEntry(input);
  const report = withProjectEngine(frame, (engine) =>
    "midi" in output
      ? exportMidi(engine, frame.snapshot, { path: output.midi })
      : renderAudio(engine, frame.snapshot, { ...output, assetBaseDir: frame.assetBaseDir }),
  );
  console.log(JSON.stringify(report, null, 2));
}
