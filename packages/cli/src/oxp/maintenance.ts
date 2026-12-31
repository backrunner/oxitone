import { mkdir, rmdir, lstat } from "node:fs/promises";
import { dirname } from "node:path";
import { manageOxpUpdates, readOxpRegistry } from "@oxitone/oxp";
import { cachePath, readCache, readSettings, writeJson, type RegistryCache } from "./settings.js";

const HOUR = 60 * 60 * 1000;
const DAY = 24 * HOUR;

export async function dueSettings(now = Date.now()) {
  if (process.env.CI || process.env.OXITONE_NO_UPDATE_CHECK === "1") return;
  const settings = await readSettings();
  if (!settings || settings.mode === "off") return;
  const cache = await readCache(settings);
  if (cache && now >= cache.checkedAt && now - cache.checkedAt < (cache.failed ? HOUR : DAY)) return;
  return settings;
}

/** Run in a disposable process, without project paths, source execution or access to engine state. */
export async function maintainOxpLibrary(now = Date.now()) {
  const settings = await dueSettings(now);
  if (!settings) return;
  const path = cachePath(settings);
  const lease = path + ".lock";
  await mkdir(dirname(path), { recursive: true });
  try {
    await mkdir(lease);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
    const info = await lstat(lease);
    if (!info.isDirectory() || now - info.mtimeMs < HOUR) return;
    await rmdir(lease);
    await mkdir(lease);
  }
  try {
    const current = await dueSettings(now);
    if (!current || cachePath(current) !== path) return;
    const previous = await readCache(settings);
    const next: RegistryCache = { formatVersion: 1, checkedAt: now };
    try {
      if (settings.mode === "apply") {
        const result = await manageOxpUpdates({
          mode: "apply",
          source: settings,
          automatic: { allowedVerified: settings.allowedVerified ?? [] },
        });
        if (result.registry) next.registry = result.registry;
        if (result.issues.length) {
          next.failed = true;
          console.error("[OXP] " + result.issues[0]!.message);
        }
      } else {
        next.registry = await readOxpRegistry(settings);
      }
    } catch (error) {
      if (previous?.registry) next.registry = previous.registry;
      next.failed = true;
      console.error("[OXP] " + String(error));
    }
    await writeJson(path, next);
  } finally {
    await rmdir(lease);
  }
}
