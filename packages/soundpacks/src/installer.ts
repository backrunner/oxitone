import { lstat, mkdir } from "node:fs/promises";
import { join } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import {
  formatSoundpackCredits,
  requireManifest,
  resolveSoundpackCacheDir,
  sha256FileSync,
  soundpackAssetPath,
  statRegularFile,
  validateAssetPackId,
} from "./cache.js";
import { SOUNDPACK_MANIFESTS } from "./manifests/index.js";
import {
  copyVerifiedFile,
  downloadWithRetry,
  encodePath,
  findSeedFile,
  normalizeBaseUrl,
  writeAtomicText,
} from "./transfer.js";
import type { PrepareSoundpackOptions, PreparedSoundpackReport, SoundpackId, SoundpackManifest } from "./types.js";

function validateConcurrency(value: number | undefined): number {
  const concurrency = value ?? 4;
  if (!Number.isInteger(concurrency) || concurrency < 1 || concurrency > 16) {
    throw new OxitoneError(ErrorCode.InvalidProject, "concurrency must be an integer between 1 and 16");
  }
  return concurrency;
}

function validateTimeoutMs(value: number | undefined): number {
  const timeoutMs = value ?? 60_000;
  if (!Number.isFinite(timeoutMs) || timeoutMs < 1_000) {
    throw new OxitoneError(ErrorCode.InvalidProject, "timeoutMs must be finite and >= 1000");
  }
  return timeoutMs;
}

async function writeAggregateCredits(cacheDir: string): Promise<void> {
  const installed = SOUNDPACK_MANIFESTS.filter((manifest) =>
    manifest.files.every((file) => {
      const info = statRegularFile(soundpackAssetPath(cacheDir, manifest.assetPackId, file.file));
      return info !== undefined && info.size === file.bytes;
    }),
  );
  if (installed.length > 0) {
    await writeAtomicText(join(cacheDir, "CREDITS.txt"), formatSoundpackCredits(installed));
  }
}

/** Download and SHA-256-verify an arbitrary manifest into the local cache directory. */
export async function prepareSoundpackManifest(
  manifest: SoundpackManifest,
  options: PrepareSoundpackOptions = {},
): Promise<PreparedSoundpackReport> {
  validateAssetPackId(manifest.assetPackId);
  const cacheDir = resolveSoundpackCacheDir(options.cacheDir);
  const packDir = join(cacheDir, manifest.assetPackId);
  const concurrency = validateConcurrency(options.concurrency);
  const timeoutMs = validateTimeoutMs(options.timeoutMs);
  const baseUrl = normalizeBaseUrl(options.baseUrl);
  const seedDirs = options.seedDirs ?? [];

  await mkdir(packDir, { recursive: true });
  if (!(await lstat(packDir)).isDirectory()) {
    throw new OxitoneError(ErrorCode.InvalidProject, `soundpack cache directory is not a directory: ${packDir}`);
  }
  let downloadedFiles = 0;
  let reusedFiles = 0;
  let seededFiles = 0;
  let downloadedBytes = 0;
  let cursor = 0;

  const worker = async (): Promise<void> => {
    while (true) {
      const index = cursor++;
      if (index >= manifest.files.length) return;
      const file = manifest.files[index]!;
      const dest = soundpackAssetPath(cacheDir, manifest.assetPackId, file.file);
      const existing = statRegularFile(dest);
      if (existing && existing.size === file.bytes && sha256FileSync(dest) === file.sha256) {
        reusedFiles++;
        continue;
      }
      const seeded = findSeedFile(manifest, file, seedDirs);
      if (seeded) {
        await copyVerifiedFile(seeded, dest, file.bytes, file.sha256);
        seededFiles++;
        continue;
      }
      const url = `${baseUrl}/${manifest.sourceRepo}/${manifest.commit}/${encodePath(file.remotePath)}`;
      await downloadWithRetry(url, dest, file, timeoutMs, options.signal);
      downloadedFiles++;
      downloadedBytes += file.bytes;
    }
  };

  await Promise.all(Array.from({ length: Math.min(concurrency, manifest.files.length) }, worker));

  const creditsPath = join(packDir, "CREDITS.txt");
  await writeAtomicText(creditsPath, formatSoundpackCredits([manifest]));
  await writeAggregateCredits(cacheDir);

  return {
    id: manifest.id,
    assetPackId: manifest.assetPackId,
    cacheDir,
    packDir,
    license: manifest.license,
    totalFiles: manifest.files.length,
    downloadedFiles,
    reusedFiles,
    seededFiles,
    downloadedBytes,
    creditsPath,
  };
}

/** Download and SHA-256-verify a soundpack into the local cache directory. */
export async function prepareSoundpack(
  id: SoundpackId,
  options: PrepareSoundpackOptions = {},
): Promise<PreparedSoundpackReport> {
  return prepareSoundpackManifest(requireManifest(id), options);
}

/** Download and verify multiple soundpacks in deterministic order. */
export async function prepareSoundpacks(
  ids: readonly SoundpackId[],
  options: PrepareSoundpackOptions = {},
): Promise<PreparedSoundpackReport[]> {
  const reports: PreparedSoundpackReport[] = [];
  for (const id of ids) {
    reports.push(await prepareSoundpack(id, options));
  }
  return reports;
}
