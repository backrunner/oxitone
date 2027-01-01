import { mkdir, rmdir, lstat } from "node:fs/promises";
import { dirname } from "node:path";
import { createOxpUpdateSession, readOxpRegistry } from "@oxitone/oxp";
import { ErrorCode } from "@oxitone/protocol";
import { profiles, includesPlugin, type RegistryProfile } from "./sources.js";
import { cachePath, readCache, readSettings, writeJson, type RegistryCache } from "./settings.js";

const HOUR = 60 * 60 * 1000;
const DAY = 24 * HOUR;

async function due(settings: RegistryProfile, now: number) {
  if (settings.mode === "off") return false;
  const cache = await readCache(settings);
  return !cache || now < cache.checkedAt || now - cache.checkedAt >= (cache.failed ? HOUR : DAY);
}

async function configured() {
  if (process.env.CI || process.env.OXITONE_NO_UPDATE_CHECK === "1") return [];
  return profiles(await readSettings());
}

/** Report a source that cannot be checked. Its damaged cache is kept and must not hide the other sources. */
export async function dueSettings(now = Date.now()) {
  for (const settings of await configured()) {
    try {
      if (await due(settings, now)) return settings;
    } catch (error) {
      console.error("[OXP] " + settings.name + " " + String(error) + " (cache: " + cachePath(settings) + ")");
    }
  }
}

/** A failed authorization, busy lease or damaged cache affects its own source only. */
export async function maintainOxpLibrary(now = Date.now()) {
  let inventory: ReturnType<typeof createOxpUpdateSession> | undefined;
  const session = () => (inventory ??= createOxpUpdateSession({ mode: "apply" }));
  for (const settings of await configured()) {
    try {
      if (await due(settings, now)) await maintainSource(settings, now, session);
    } catch (error) {
      console.error("[OXP] " + settings.name + " " + String(error));
    }
  }
}

async function maintainSource(
  settings: RegistryProfile,
  now: number,
  session: () => ReturnType<typeof createOxpUpdateSession>,
) {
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
    const current = (await configured()).find((s) => s.name === settings.name);
    if (!current || cachePath(current) !== path || !(await due(current, now))) return;
    const previous = await readCache(settings);
    const next: RegistryCache = { formatVersion: 1, checkedAt: now };
    try {
      if (settings.mode === "apply") {
        const run = await session();
        const result = await run({
          source: settings,
          includesPlugin: (id) => includesPlugin(settings, id),
          automatic: { allowedVerified: settings.allowedVerified ?? [] },
        });
        if (result.registry) next.registry = result.registry;
        // The shared inventory also reports damaged files that belong to no source or to another one.
        const failures = result.issues.filter((issue) => result.plugins.some((p) => p.path === issue.path));
        if (failures.length) {
          next.failed = true;
          // A refused archive invalidates this authorization. A local mismatch keeps the verified index.
          if (settings.auth && failures.some((f) => f.code === ErrorCode.AssetUnavailable)) delete next.registry;
          console.error("[OXP] " + settings.name + " " + failures[0]!.message);
        }
      } else {
        next.registry = await readOxpRegistry(settings);
      }
    } catch (error) {
      if (!settings.auth && previous?.registry) next.registry = previous.registry;
      next.failed = true;
      console.error("[OXP] " + settings.name + " " + String(error));
    }
    await writeJson(path, next);
  } finally {
    await rmdir(lease);
  }
}
