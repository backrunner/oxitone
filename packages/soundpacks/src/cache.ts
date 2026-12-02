import { createHash } from "node:crypto";
import { closeSync, lstatSync, openSync, readSync, type Stats } from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, join, relative, resolve } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { SOUNDPACK_MANIFESTS } from "./manifests/index.js";
import type {
  AssetPackId,
  SoundpackCategory,
  SoundpackFileSpec,
  SoundpackId,
  SoundpackLicense,
  SoundpackManifest,
  SoundpackSummary,
  SoundpackVerification,
} from "./types.js";

const MANIFEST_MAP: ReadonlyMap<string, SoundpackManifest> = new Map(SOUNDPACK_MANIFESTS.map((m) => [m.id, m]));
export const SOUNDPACK_IDS: readonly SoundpackId[] = SOUNDPACK_MANIFESTS.map((m) => m.id);

function readEnvCacheDir(): string | undefined {
  try {
    return process.env.OXITONE_SOUNDPACK_DIR;
  } catch {
    return undefined;
  }
}

const ASSET_PACK_ID_PATTERN = /^[a-z0-9][a-z0-9-]*$/;

/** Validate a soundpack asset directory identifier against strict safe characters. */
export function validateAssetPackId(assetPackId: string): string {
  if (!ASSET_PACK_ID_PATTERN.test(assetPackId)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid soundpack assetPackId: ${assetPackId}`);
  }
  return assetPackId;
}

/** Resolve the local cache root without touching the network or throwing under denied env permissions. */
export function resolveSoundpackCacheDir(cacheDir?: string): string {
  const candidate = cacheDir ?? readEnvCacheDir();
  if (candidate !== undefined) {
    if (typeof candidate !== "string" || !candidate.trim() || candidate.includes("\0")) {
      throw new OxitoneError(ErrorCode.InvalidProject, "cacheDir must be a non-empty local path without NUL");
    }
    return resolve(candidate);
  }
  try {
    return join(homedir(), ".cache", "oxitone", "soundpacks");
  } catch (error) {
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `failed to resolve soundpack cache directory: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
}

/** Resolve a pack sample path and reject any manifest path attempting directory traversal. */
export function soundpackAssetPath(cacheDir: string, assetPackId: AssetPackId, file: string): string {
  validateAssetPackId(assetPackId);
  if (!file || file.includes("\0") || file.includes("\\") || isAbsolute(file)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid soundpack file path: ${file}`);
  }
  const packRoot = resolve(cacheDir, assetPackId);
  const full = resolve(packRoot, file);
  const rel = relative(packRoot, full);
  if (!rel || rel === ".." || rel.startsWith("../") || isAbsolute(rel)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `soundpack file escapes pack directory: ${file}`);
  }
  return full;
}

/** Look up a compiled soundpack manifest by ID. */
export function getSoundpackManifest(id: SoundpackId): SoundpackManifest {
  const manifest = MANIFEST_MAP.get(id);
  if (!manifest) {
    throw new OxitoneError(ErrorCode.InvalidProject, `unknown soundpack: ${String(id)}`);
  }
  return structuredClone(manifest);
}

export function requireManifest(id: SoundpackId): SoundpackManifest {
  const manifest = MANIFEST_MAP.get(id);
  if (!manifest) {
    throw new OxitoneError(ErrorCode.InvalidProject, `unknown soundpack: ${String(id)}`);
  }
  return manifest;
}

export function statRegularFile(path: string): Stats | undefined {
  try {
    const info = lstatSync(path);
    return info.isFile() ? info : undefined;
  } catch {
    return undefined;
  }
}

export function sha256FileSync(path: string): string {
  const fd = openSync(path, "r");
  try {
    const hasher = createHash("sha256");
    const buffer = Buffer.allocUnsafe(65_536);
    while (true) {
      const bytesRead = readSync(fd, buffer, 0, buffer.length, null);
      if (bytesRead === 0) break;
      hasher.update(bytesRead === buffer.length ? buffer : buffer.subarray(0, bytesRead));
    }
    return hasher.digest("hex");
  } finally {
    closeSync(fd);
  }
}

export function verifySoundpackFiles(
  manifest: SoundpackManifest,
  cacheDir: string,
  files: readonly SoundpackFileSpec[] = manifest.files,
): SoundpackVerification {
  const missingFiles: string[] = [];
  const mismatchedFiles: string[] = [];
  let verifiedFiles = 0;

  for (const file of files) {
    const path = soundpackAssetPath(cacheDir, manifest.assetPackId, file.file);
    const info = statRegularFile(path);
    if (!info) {
      missingFiles.push(file.file);
      continue;
    }
    if (info.size !== file.bytes || sha256FileSync(path) !== file.sha256) {
      mismatchedFiles.push(file.file);
      continue;
    }
    verifiedFiles++;
  }

  return {
    id: manifest.id,
    assetPackId: manifest.assetPackId,
    cacheDir,
    ok: missingFiles.length === 0 && mismatchedFiles.length === 0,
    verifiedFiles,
    missingFiles,
    mismatchedFiles,
  };
}

/** Verify every file in a soundpack against its pinned byte length and SHA-256 digest. */
export function verifySoundpack(id: SoundpackId, options: { cacheDir?: string } = {}): SoundpackVerification {
  const manifest = requireManifest(id);
  const cacheDir = resolveSoundpackCacheDir(options.cacheDir);
  return verifySoundpackFiles(manifest, cacheDir);
}

/** List available soundpacks with lightweight local installation status checks. */
export function listSoundpacks(
  options: { category?: SoundpackCategory; license?: SoundpackLicense; cacheDir?: string } = {},
): SoundpackSummary[] {
  const cacheDir = resolveSoundpackCacheDir(options.cacheDir);
  return SOUNDPACK_MANIFESTS.filter((m) => {
    if (options.category !== undefined && m.category !== options.category) return false;
    if (options.license !== undefined && m.license !== options.license) return false;
    return true;
  }).map((m) => {
    let totalBytes = 0;
    let installed = m.files.length > 0;
    for (const file of m.files) {
      totalBytes += file.bytes;
      if (installed) {
        const info = statRegularFile(soundpackAssetPath(cacheDir, m.assetPackId, file.file));
        if (!info || info.size !== file.bytes) installed = false;
      }
    }
    return {
      id: m.id,
      assetPackId: m.assetPackId,
      name: m.name,
      category: m.category,
      license: m.license,
      keyRange: m.keyRange,
      fileCount: m.files.length,
      regionCount: m.regions.length,
      totalBytes,
      installed,
      cacheDir,
      sourceRepo: m.sourceRepo,
      commit: m.commit,
      credit: m.credit,
    };
  });
}

/** Render deterministic attribution and license provenance for installed soundpacks. */
export function formatSoundpackCredits(manifests: readonly SoundpackManifest[]): string {
  const unique = new Map<AssetPackId, SoundpackManifest>();
  for (const manifest of manifests) {
    if (!unique.has(manifest.assetPackId)) unique.set(manifest.assetPackId, manifest);
  }
  const ordered = [...unique.values()].sort((a, b) => a.assetPackId.localeCompare(b.assetPackId));
  const lines = [
    "Oxitone Soundpacks Attribution & License Manifest",
    "================================================",
    "",
  ];
  for (const manifest of ordered) {
    lines.push(`[${manifest.assetPackId}] ${manifest.name}`);
    lines.push(`License: ${manifest.license} (${manifest.licenseUrl})`);
    lines.push(`Source: https://github.com/${manifest.sourceRepo} @ ${manifest.commit}`);
    lines.push(`Credit: ${manifest.credit}`);
    lines.push("");
  }
  return lines.join("\n");
}
