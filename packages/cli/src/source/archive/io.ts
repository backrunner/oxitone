import { constants } from "node:fs";
import { lstat, open, realpath, type FileHandle } from "node:fs/promises";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { invalid } from "./format.js";

export function changed(message: string): never {
  throw new OxitoneError(ErrorCode.SourceChanged, message);
}

export async function archiveOperation<T>(path: string, action: () => Promise<T>): Promise<T> {
  try {
    return await action();
  } catch (cause) {
    if (OxitoneError.isOxitoneError(cause)) throw cause;
    const code = (cause as NodeJS.ErrnoException).code;
    if (code === "Z_DATA_ERROR" || code === "Z_BUF_ERROR") invalid("corrupt compressed data");
    if (code === "EEXIST") invalid("destination already exists: " + path);
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `Cannot access ${path}: ${cause instanceof Error ? cause.message : String(cause)}`,
      { cause },
    );
  }
}

export async function requireAbsent(path: string): Promise<void> {
  try {
    await lstat(path);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return;
    throw error;
  }
  invalid("destination already exists: " + path);
}

/** Compare both file identity and content timestamps, including replacement through rename. */
export function identity(stat: {
  dev: number;
  ino: number;
  size: number;
  ctimeMs: number;
  mtimeMs: number;
  nlink: number;
}): string {
  return [stat.dev, stat.ino, stat.size, stat.ctimeMs, stat.mtimeMs, stat.nlink].join("/");
}

export async function openFile(path: string): Promise<FileHandle> {
  const info = await lstat(path);
  if (!info.isFile() || info.nlink !== 1) invalid("expected an ordinary file without links: " + path);
  const handle = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const actual = await handle.stat();
    if (!actual.isFile() || identity(actual) !== identity(info)) changed("File replaced: " + path);
    return handle;
  } catch (error) {
    await handle.close();
    throw error;
  }
}

export async function realDirectory(path: string): Promise<string> {
  if (!(await lstat(path)).isDirectory()) invalid("expected an ordinary directory: " + path);
  return realpath(path);
}

export async function readBytes(file: FileHandle, offset: number, size: number): Promise<Buffer> {
  const buffer = Buffer.allocUnsafe(size);
  let cursor = 0;
  while (cursor < size) {
    const { bytesRead } = await file.read(buffer, cursor, size - cursor, offset + cursor);
    if (!bytesRead) invalid("unexpected end of file");
    cursor += bytesRead;
  }
  return buffer;
}

export async function* fileChunks(file: FileHandle, offset: number, size: number) {
  for (let cursor = 0; cursor < size; cursor += 256 * 1024) {
    yield await readBytes(file, offset + cursor, Math.min(256 * 1024, size - cursor));
  }
}

export async function writeBytes(file: FileHandle, buffer: Buffer, offset: number): Promise<number> {
  let cursor = 0;
  while (cursor < buffer.length) {
    const { bytesWritten } = await file.write(buffer, cursor, buffer.length - cursor, offset + cursor);
    if (!bytesWritten) throw new OxitoneError(ErrorCode.AssetUnavailable, "Unable to finish writing project");
    cursor += bytesWritten;
  }
  return offset + cursor;
}
