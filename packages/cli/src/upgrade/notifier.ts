import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { compareSemver, parseSemver } from "@oxitone/protocol";
import { cliPackageVersion } from "../source/files/project-compatibility.js";
import { detectInstallProvenance } from "./provenance.js";
import { fetchTargetRelease } from "./release-feed.js";

export interface UpdateCheckCache {
  readonly formatVersion: 1;
  readonly checkedAtMs: number;
  readonly latestVersion: string;
}

const TTL_MS = 24 * 60 * 60 * 1000;
const CLI_ENTRY = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
// OXP distribution may run with private registry credentials or an offline signing key.
const QUIET_COMMANDS = new Set(["oxp", "doctor", "render", "export-midi", "inspect", "import", "upgrade", "project"]);

export function resolveUpdateCachePath(env: NodeJS.ProcessEnv = process.env): string {
  const custom = env.OXITONE_CACHE_DIR?.trim();
  const base = custom ? resolve(custom) : join(homedir(), ".cache", "oxitone");
  return join(base, "update-check.json");
}

export function readUpdateCheckCache(env: NodeJS.ProcessEnv = process.env): UpdateCheckCache | undefined {
  const path = resolveUpdateCachePath(env);
  if (!existsSync(path)) return undefined;
  try {
    const raw = JSON.parse(readFileSync(path, "utf8")) as Partial<UpdateCheckCache>;
    if (
      raw &&
      raw.formatVersion === 1 &&
      typeof raw.checkedAtMs === "number" &&
      Number.isFinite(raw.checkedAtMs) &&
      typeof raw.latestVersion === "string" &&
      parseSemver(raw.latestVersion)
    ) {
      return raw as UpdateCheckCache;
    }
  } catch {
    return undefined;
  }
  return undefined;
}

export function writeUpdateCheckCache(
  latestVersion: string,
  nowMs = Date.now(),
  env: NodeJS.ProcessEnv = process.env,
): void {
  if (!parseSemver(latestVersion)) return;
  const path = resolveUpdateCachePath(env);
  mkdirSync(dirname(path), { recursive: true });
  const temp = `${path}.${randomUUID()}.tmp`;
  try {
    const payload: UpdateCheckCache = {
      formatVersion: 1,
      checkedAtMs: nowMs,
      latestVersion,
    };
    writeFileSync(temp, `${JSON.stringify(payload, null, 2)}\n`, "utf8");
    renameSync(temp, path);
  } finally {
    rmSync(temp, { force: true });
  }
}

export async function refreshUpdateCheckCache(env: NodeJS.ProcessEnv = process.env): Promise<string | undefined> {
  const provenance = detectInstallProvenance({ env });
  const release = await fetchTargetRelease({ channel: provenance.channel, env, timeoutMs: 5_000 });
  writeUpdateCheckCache(release.version, Date.now(), env);
  return release.version;
}

export function formatCachedUpdateNotice(
  currentVersion = cliPackageVersion(),
  env: NodeJS.ProcessEnv = process.env,
): string | undefined {
  const cached = readUpdateCheckCache(env);
  if (!cached) return undefined;
  const current = parseSemver(currentVersion);
  const latest = parseSemver(cached.latestVersion);
  if (!current || !latest || compareSemver(latest, current) <= 0) return undefined;
  const provenance = detectInstallProvenance({ env });
  return `Update available: oxitone ${currentVersion} -> ${cached.latestVersion} (run \`${provenance.upgradeCommand}\`)`;
}

export function maybeNotifyUpdateAvailable(
  command: string,
  env: NodeJS.ProcessEnv = process.env,
  nowMs = Date.now(),
): void {
  if (QUIET_COMMANDS.has(command)) return;
  if (env.OXITONE_NO_UPDATE_CHECK === "1") return;
  const forced = env.OXITONE_FORCE_UPDATE_CHECK === "1";
  if (!forced && (Boolean(env.CI) || !process.stderr.isTTY)) return;

  const notice = formatCachedUpdateNotice(cliPackageVersion(), env);
  if (notice) console.error(notice);

  const cached = readUpdateCheckCache(env);
  if (!cached || nowMs - cached.checkedAtMs >= TTL_MS) {
    try {
      const child = spawn(process.execPath, [CLI_ENTRY, "upgrade", "--refresh-cache"], {
        detached: true,
        stdio: "ignore",
        env: { ...env, OXITONE_NO_UPDATE_CHECK: "1" },
      });
      child.unref();
    } catch {
      /* Never interrupt user commands when background update refresh cannot spawn. */
    }
  }
}
