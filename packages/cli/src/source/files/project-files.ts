import { open, stat } from "node:fs/promises";
import { resolve } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { SourceOwnership, type SourceOwnershipOptions } from "./ownership.js";
import { scanSourceTree } from "./source-tree.js";

export const SOURCE_FILE_LIMIT = 8 * 1024 * 1024;
export const SOURCE_PROJECT_LIMIT = 32 * 1024 * 1024;

/** Read UTF-8 source with a byte cap before allocating an unbounded string. */
export async function readSourceText(path: string, limit = SOURCE_FILE_LIMIT): Promise<string> {
  const metadata = await stat(path);
  if (!metadata.isFile() || metadata.size > limit)
    throw new OxitoneError(ErrorCode.BudgetExceeded, "source file exceeds 8 MiB");
  const handle = await open(path, "r");
  try {
    const chunks: Buffer[] = [];
    let total = 0;
    const chunkSize = 64 * 1024;
    while (total <= limit) {
      const chunk = Buffer.allocUnsafe(Math.min(chunkSize, limit + 1 - total));
      const result = await handle.read(chunk, 0, chunk.byteLength, total);
      if (result.bytesRead === 0) break;
      total += result.bytesRead;
      chunks.push(result.bytesRead === chunk.byteLength ? chunk : chunk.subarray(0, result.bytesRead));
      if (total > limit) throw new OxitoneError(ErrorCode.BudgetExceeded, "source file exceeds 8 MiB");
    }
    const bytes = Buffer.concat(chunks, total),
      text = bytes.toString("utf8");
    if (!Buffer.from(text).equals(bytes)) throw new OxitoneError(ErrorCode.DraftInvalid, "source requires valid UTF-8");
    return text;
  } finally {
    await handle.close();
  }
}

export async function projectSourceFiles(roots: readonly string[], options: SourceOwnershipOptions = {}) {
  const ownership = await SourceOwnership.open(roots, [], options);
  const { candidates, directories } = await scanSourceTree(roots, options.exclude);
  if (options.manifestPath) candidates.add(resolve(options.manifestPath));
  const staged = await ownership.stageDiscovery(candidates);
  const files = new Map<string, string>();
  let total = 0;
  for (const path of staged.paths) {
    const text = await readSourceText(path);
    total += Buffer.byteLength(text);
    if (total > SOURCE_PROJECT_LIMIT)
      throw new OxitoneError(ErrorCode.BudgetExceeded, "project source text exceeds 32 MiB");
    files.set(path, text);
  }
  staged.commit(files);
  return { ownership, files, directories };
}
