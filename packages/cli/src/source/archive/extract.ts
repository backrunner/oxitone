import { createHash } from "node:crypto";
import { lstat, mkdir, mkdtemp, rename, rm, type FileHandle, open } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { pipeline } from "node:stream/promises";
import { createInflate } from "node:zlib";
import { resolveSourceProject } from "../files/project-config.js";
import { ProjectPackages } from "./plugins.js";
import { syncDirectory } from "../save/save-files.js";
import {
  decodeHeader,
  decodeIndex,
  DIGEST_BYTES,
  HEADER_BYTES,
  invalid,
  limit,
  MAX_ARCHIVE,
  type ArchiveEntry,
} from "./format.js";
import {
  archiveOperation,
  changed,
  fileChunks,
  identity,
  openFile,
  readBytes,
  requireAbsent,
  writeBytes,
} from "./io.js";

async function fingerprint(file: FileHandle, length: number): Promise<string> {
  if (length < HEADER_BYTES + DIGEST_BYTES) invalid("truncated archive");
  if (length > MAX_ARCHIVE) limit("archive size limit");
  const hash = createHash("sha256");
  for await (const part of fileChunks(file, 0, length - DIGEST_BYTES)) hash.update(part);
  const digest = hash.digest();
  if (!digest.equals(await readBytes(file, length - DIGEST_BYTES, DIGEST_BYTES))) invalid("SHA-256 mismatch");
  return digest.toString("hex");
}

/** Re-hash the old file, including compressed data, before replacing an open project. */
export async function checkOriginal(path: string, expected: string): Promise<string> {
  try {
    const file = await openFile(path);
    try {
      const info = await file.stat();
      if ((await fingerprint(file, info.size)) === expected && identity(info) === identity(await file.stat()))
        return identity(info);
    } finally {
      await file.close();
    }
  } catch {
    // Missing, corrupt, replaced and redirected originals all keep the draft open for recovery.
  }
  changed("The original .oxi file changed or is unavailable. Save a copy before reopening it.");
}

/** The accepted-read verification can be slow. Recheck the destination immediately before publication. */
export async function confirmOriginal(path: string, previous: string): Promise<void> {
  const current = await lstat(path).catch(() => undefined);
  if (!current?.isFile() || identity(current) !== previous)
    changed("The original .oxi file changed during save. Save a copy before reopening it.");
}

async function extractFiles(
  root: string,
  entries: readonly ArchiveEntry[],
  stream: AsyncIterable<Buffer>,
): Promise<void> {
  const chunks = stream[Symbol.asyncIterator]();
  let chunk: Buffer = Buffer.alloc(0);
  for (const entry of entries) {
    const output = join(root, entry.path);
    if (entry.kind === "directory") {
      await mkdir(output, { mode: 0o700 });
      continue;
    }
    const handle = await open(output, "wx", entry.kind === "executable" ? 0o700 : 0o600);
    try {
      let offset = 0;
      while (offset < entry.bytes) {
        if (!chunk.length) {
          const next = await chunks.next();
          if (next.done) invalid("incomplete file payload");
          chunk = next.value;
        }
        const size = Math.min(chunk.length, entry.bytes - offset);
        offset = await writeBytes(handle, chunk.subarray(0, size), offset);
        chunk = chunk.subarray(size);
      }
    } finally {
      await handle.close();
    }
  }
  if (chunk.length || !(await chunks.next()).done) invalid("data beyond declared payload");
}

/** Extract into a private, new directory only. No project code or package managers run here. */
export async function extractArchive(path: string, root: string): Promise<string> {
  return archiveOperation(path, async () => {
    const file = await openFile(path);
    try {
      const initial = await file.stat();
      const raw = await readBytes(file, 0, HEADER_BYTES);
      const header = decodeHeader(raw);
      const start = HEADER_BYTES + header.length;
      const length = initial.size - DIGEST_BYTES - start;
      if (length <= 0) invalid("missing payload");
      const digest = await fingerprint(file, initial.size);
      const index = await readBytes(file, HEADER_BYTES, header.length);
      const entries = decodeIndex(header, index);
      const hash = createHash("sha256").update(raw).update(index);
      async function* compressed() {
        for await (const part of fileChunks(file, start, length)) {
          hash.update(part);
          yield part;
        }
      }
      const inflate = createInflate({ chunkSize: 64 * 1024 });
      await pipeline(compressed(), inflate, async (parts) => extractFiles(root, entries, parts));
      if (inflate.bytesWritten !== length) invalid("unexpected trailing compressed data");
      if (hash.digest("hex") !== digest || identity(await file.stat()) !== identity(initial))
        changed("Archive changed during unpack");
      const project = await resolveSourceProject(root);
      new ProjectPackages(project.config).validate(entries);
      return digest;
    } finally {
      await file.close();
    }
  });
}

/** Restore a source directory beside the archive by default. Existing targets are never merged. */
export async function unpackProject(input: string, output?: string): Promise<string> {
  const path = resolve(input);
  const destination = resolve(output ?? path.slice(0, -4));
  return archiveOperation(destination, async () => {
    if (!/^.+\.oxi$/i.test(basename(path))) invalid("expected a named .oxi file");
    if (/\.oxi$/i.test(basename(destination))) invalid("choose a directory name without .oxi");
    await requireAbsent(destination);
    const parent = dirname(destination);
    await mkdir(parent, { recursive: true });
    const temporary = await mkdtemp(join(parent, ".oxitone-archive-"));
    try {
      await extractArchive(path, temporary);
      await requireAbsent(destination);
      await rename(temporary, destination);
      await syncDirectory(parent);
    } finally {
      await rm(temporary, { force: true, recursive: true });
    }
    return destination;
  });
}
