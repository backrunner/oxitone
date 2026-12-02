import { createHash } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { sha256FileSync, statRegularFile } from "./cache.js";
import type { SoundpackFileSpec, SoundpackManifest } from "./types.js";

const DEFAULT_RAW_BASE = "https://raw.githubusercontent.com";
let partialSequence = 0;

export function encodePath(remotePath: string): string {
  return remotePath
    .split("/")
    .map((segment) => encodeURIComponent(segment))
    .join("/");
}

export function normalizeBaseUrl(baseUrl: string | undefined): string {
  const raw = baseUrl ?? DEFAULT_RAW_BASE;
  let parsed: URL;
  try {
    parsed = new URL(raw);
  } catch {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid soundpack baseUrl: ${raw}`);
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new OxitoneError(ErrorCode.InvalidProject, `soundpack baseUrl must use http or https: ${raw}`);
  }
  if (parsed.search || parsed.hash) {
    throw new OxitoneError(ErrorCode.InvalidProject, `soundpack baseUrl must not include query or hash: ${raw}`);
  }
  return raw.replace(/\/+$/, "");
}

export async function writeAtomicText(path: string, text: string): Promise<void> {
  await mkdir(dirname(path), { recursive: true });
  const partial = `${path}.${process.pid}.${partialSequence++}.partial`;
  try {
    await writeFile(partial, text, "utf8");
    await rename(partial, path);
  } finally {
    await rm(partial, { force: true });
  }
}

export async function copyVerifiedFile(
  source: string,
  dest: string,
  expectedBytes: number,
  expectedHash: string,
): Promise<void> {
  await mkdir(dirname(dest), { recursive: true });
  const partial = `${dest}.${process.pid}.${partialSequence++}.partial`;
  try {
    await new Promise<void>((resolveCopy, rejectCopy) => {
      const reader = createReadStream(source);
      const writer = createWriteStream(partial);
      const hasher = createHash("sha256");
      let received = 0;
      const fail = (error: unknown) => {
        reader.destroy();
        writer.destroy();
        rejectCopy(error);
      };
      reader.on("data", (chunk: string | Buffer) => {
        const buf = typeof chunk === "string" ? Buffer.from(chunk) : chunk;
        received += buf.byteLength;
        if (received > expectedBytes) {
          fail(new OxitoneError(ErrorCode.AssetUnavailable, `seed file exceeded expected size: ${source}`));
          return;
        }
        hasher.update(buf);
      });
      reader.on("error", fail);
      writer.on("error", fail);
      writer.on("finish", () => {
        if (received !== expectedBytes || hasher.digest("hex") !== expectedHash) {
          rejectCopy(new OxitoneError(ErrorCode.AssetUnavailable, `seed hash or size mismatch: ${source}`));
          return;
        }
        resolveCopy();
      });
      reader.pipe(writer);
    });
    await rename(partial, dest);
  } finally {
    await rm(partial, { force: true });
  }
}

export function findSeedFile(
  manifest: SoundpackManifest,
  file: SoundpackFileSpec,
  seedDirs: readonly string[],
): string | undefined {
  for (const dir of seedDirs) {
    for (const candidate of [
      join(dir, file.file),
      join(dir, manifest.assetPackId, file.file),
      join(dir, basename(file.file)),
    ]) {
      const info = statRegularFile(candidate);
      if (info && info.size === file.bytes && sha256FileSync(candidate) === file.sha256) {
        return candidate;
      }
    }
  }
  return undefined;
}

async function fetchToVerifiedPartial(
  url: string,
  dest: string,
  file: SoundpackFileSpec,
  timeoutMs: number,
  signal: AbortSignal | undefined,
): Promise<void> {
  await mkdir(dirname(dest), { recursive: true });
  const partial = `${dest}.${process.pid}.${partialSequence++}.partial`;
  try {
    const requestSignal = signal
      ? AbortSignal.any([signal, AbortSignal.timeout(timeoutMs)])
      : AbortSignal.timeout(timeoutMs);
    const response = await fetch(url, { signal: requestSignal });
    if (!response.ok || !response.body) {
      const retryable = response.status === 429 || response.status >= 500;
      const err = new OxitoneError(
        ErrorCode.AssetUnavailable,
        `soundpack download failed: ${file.file} (${response.status})`,
      );
      throw Object.assign(err, { retryable });
    }
    const reader = response.body.getReader();
    const hasher = createHash("sha256");
    const writer = createWriteStream(partial);
    let writeError: unknown;
    writer.on("error", (error) => {
      writeError = error;
    });
    let received = 0;
    try {
      while (true) {
        if (writeError !== undefined) throw writeError;
        const { value, done } = await reader.read();
        if (done) break;
        if (writeError !== undefined) throw writeError;
        received += value.byteLength;
        if (received > file.bytes) {
          throw new OxitoneError(ErrorCode.AssetUnavailable, `oversized soundpack file: ${file.file}`);
        }
        hasher.update(value);
        if (!writer.write(value)) {
          await new Promise<void>((resolveDrain, rejectDrain) => {
            if (writeError !== undefined) {
              rejectDrain(writeError);
              return;
            }
            writer.once("drain", resolveDrain);
            writer.once("error", rejectDrain);
          });
        }
      }
      if (writeError !== undefined) throw writeError;
      await new Promise<void>((resolveEnd, rejectEnd) => {
        writer.once("finish", resolveEnd);
        writer.once("error", rejectEnd);
        writer.end();
      });
    } catch (error) {
      writer.destroy();
      throw error;
    } finally {
      await reader.cancel().catch(() => {});
    }
    if (received !== file.bytes || hasher.digest("hex") !== file.sha256) {
      throw new OxitoneError(ErrorCode.AssetUnavailable, `soundpack hash or size mismatch: ${file.file}`);
    }
    await rename(partial, dest);
  } finally {
    await rm(partial, { force: true });
  }
}

export async function downloadWithRetry(
  url: string,
  dest: string,
  file: SoundpackFileSpec,
  timeoutMs: number,
  signal: AbortSignal | undefined,
): Promise<void> {
  for (let attempt = 1; attempt <= 5; attempt++) {
    try {
      await fetchToVerifiedPartial(url, dest, file, timeoutMs, signal);
      return;
    } catch (error) {
      const retryable =
        attempt < 5 &&
        !signal?.aborted &&
        ((error as { retryable?: boolean }).retryable === true || !(error instanceof OxitoneError));
      if (!retryable) {
        if (error instanceof OxitoneError) throw error;
        throw new OxitoneError(
          ErrorCode.AssetUnavailable,
          `soundpack download failed: ${file.file} (${error instanceof Error ? error.message : String(error)})`,
          { cause: error },
        );
      }
      await new Promise((resolveWait) => setTimeout(resolveWait, attempt * 500));
    }
  }
}
