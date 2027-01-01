import { createHash, randomUUID } from "node:crypto";
import { lstat, mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { OXP_HOST_VERSION, currentTargetId, parseOxpRegistry, resolveGlobalPluginDirs } from "@oxitone/oxp";
import { ErrorCode, OxitoneError, type OxpRegistry } from "@oxitone/protocol";

import { parseSettings, profiles, type RegistryProfile, type UpdateSettings } from "./sources.js";

export function settingsPath() {
  return resolve(process.env.OXITONE_OXP_CONFIG?.trim() || join(homedir(), ".config", "oxitone", "oxp-updates.json"));
}

export function cachePath(settings: RegistryProfile) {
  const directory = process.env.OXITONE_CACHE_DIR?.trim() || join(homedir(), ".cache", "oxitone");
  const fingerprint = JSON.stringify([
    settings.name,
    settings.registry,
    settings.productId,
    settings.plugins,
    settings.excluded,
    settings.auth,
    settings.publicKey,
    settings.mode,
    settings.allowedVerified,
    OXP_HOST_VERSION,
    currentTargetId(),
    resolveGlobalPluginDirs(),
  ]);
  return resolve(directory, "oxp-" + createHash("sha256").update(fingerprint).digest("hex") + ".json");
}

export async function readVersionedFile(path: string, maxBytes: number): Promise<Record<string, unknown> | undefined> {
  const info = await lstat(path).catch((error: NodeJS.ErrnoException) => {
    if (error.code !== "ENOENT") throw error;
    return undefined;
  });
  if (!info) return;
  if (!info.isFile() || info.size > maxBytes)
    throw new OxitoneError(ErrorCode.InvalidProject, `Invalid or oversized OXP metadata at ${path}`);
  let data;
  try {
    data = JSON.parse(await readFile(path, "utf8"));
  } catch {
    throw new OxitoneError(ErrorCode.InvalidProject, "Invalid OXP metadata file");
  }
  if (data?.formatVersion !== 1)
    throw new OxitoneError(ErrorCode.ProtocolVersionUnsupported, `Unsupported OXP metadata version at ${path}`);
  return data;
}

export async function writeJson(path: string, value: unknown) {
  await mkdir(dirname(path), { recursive: true });
  const temp = `${path}.${randomUUID()}.tmp`;
  try {
    await writeFile(temp, JSON.stringify(value) + "\n", { flag: "wx", mode: 0o600 });
    await rename(temp, path);
  } finally {
    await rm(temp, { force: true });
  }
}

/** Trust is established by user settings only, never by a project, package or cached feed. */
export async function readSettings(): Promise<UpdateSettings | undefined> {
  const data = await readVersionedFile(settingsPath(), 128 * 1024);
  return data ? parseSettings(data) : undefined;
}

export interface RegistryCache {
  formatVersion: 1;
  checkedAt: number;
  registry?: OxpRegistry;
  failed?: boolean;
}

export async function readCache(settings: RegistryProfile): Promise<RegistryCache | undefined> {
  const data = await readVersionedFile(cachePath(settings), 8 * 1024 * 1024);
  if (!data) return;
  if (typeof data.checkedAt !== "number" || !Number.isSafeInteger(data.checkedAt))
    throw new OxitoneError(ErrorCode.InvalidProject, "Invalid OXP registry cache timestamp");
  return {
    formatVersion: 1,
    checkedAt: data.checkedAt,
    ...(data.registry ? { registry: parseOxpRegistry(data.registry) } : {}),
    ...(data.failed === true ? { failed: true } : {}),
  };
}

/** Presentation only. Corrupt or unavailable settings must not block a local DAW session. */
export async function catalogRegistry(profile?: RegistryProfile) {
  try {
    const settings = profile ?? profiles(await readSettings()).find((s) => s.name === "default");
    if (settings && settings.mode !== "off") {
      const cache = await readCache(settings);
      if (cache) return { ...cache, allowedVerified: settings.allowedVerified ?? [] };
    }
  } catch {
    return undefined;
  }
}
