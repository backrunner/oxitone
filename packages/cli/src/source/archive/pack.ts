import { createHash, randomUUID } from "node:crypto";
import { link, mkdir, open, rename, rm, rmdir } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { pipeline } from "node:stream/promises";
import { createDeflate } from "node:zlib";
import { ordinaryDirectory, syncDirectory, withSaveLock } from "../save/save-files.js";
import { checkOriginal, confirmOriginal } from "./extract.js";
import { encodeIndex, invalid, isOxi } from "./format.js";
import { inventory, projectBytes, verifyInventory, withDrafts } from "./inventory.js";
import { archiveOperation, realDirectory, requireAbsent, writeBytes } from "./io.js";

interface DocumentPublication {
  readonly digest?: string;
  readonly drafts?: ReadonlyMap<string, string | null>;
  readonly check: () => Promise<void>;
}

async function writeArchive(
  root: string,
  temporary: string,
  drafts?: ReadonlyMap<string, string | null>,
): Promise<string> {
  const file = await open(temporary, "wx", 0o600);
  try {
    const original = await inventory(root, drafts);
    const entries = drafts ? withDrafts(root, original, drafts) : original;
    const index = encodeIndex(entries);
    let offset = await writeBytes(file, index, 0);
    const hash = createHash("sha256").update(index);
    // The entire ordered payload shares one zlib stream, including file boundaries.
    await pipeline(projectBytes(root, entries), createDeflate({ level: 6, chunkSize: 64 * 1024 }), async (parts) => {
      for await (const part of parts) {
        hash.update(part);
        offset = await writeBytes(file, part, offset);
      }
    });
    const digest = hash.digest();
    await writeBytes(file, digest, offset);
    await file.sync();
    await verifyInventory(root, original, drafts);
    return digest.toString("hex");
  } finally {
    await file.close();
  }
}

async function replaceOriginal(
  temporary: string,
  path: string,
  original: DocumentPublication,
  digest: string,
): Promise<void> {
  const key = createHash("sha256").update(basename(path).normalize("NFC").toLowerCase()).digest("hex");
  const lock = join(dirname(path), ".oxitone-archive-" + key);
  await ordinaryDirectory(lock);
  try {
    await withSaveLock(lock, async () => {
      const previous = await checkOriginal(path, digest);
      await original.check();
      await confirmOriginal(path, previous);
      await rename(temporary, path);
      await syncDirectory(dirname(path));
    });
  } finally {
    await rmdir(lock).catch(() => {});
  }
}

export async function publishArchive(directory: string, path: string, document?: DocumentPublication): Promise<string> {
  return archiveOperation(path, async () => {
    if (!isOxi(path) || basename(path).length <= 4) invalid("choose a named output with the .oxi extension");
    const root = await realDirectory(directory);
    if (!document?.digest) {
      await requireAbsent(path);
      await mkdir(dirname(path), { recursive: true });
    }
    const temporary = join(dirname(path), ".oxitone-archive-" + randomUUID() + ".tmp");
    try {
      const digest = await writeArchive(root, temporary, document?.drafts);
      if (document?.digest) await replaceOriginal(temporary, path, document, document.digest);
      else {
        await document?.check();
        await link(temporary, path);
        await syncDirectory(dirname(path));
      }
      return digest;
    } finally {
      await rm(temporary, { force: true });
    }
  });
}

/** Pack a directory with oxitone.json into a new single-file source project without executing it. */
export async function packProject(input: string, output?: string): Promise<string> {
  const directory = resolve(input);
  const destination = resolve(output ?? directory + ".oxi");
  await publishArchive(directory, destination);
  return destination;
}
