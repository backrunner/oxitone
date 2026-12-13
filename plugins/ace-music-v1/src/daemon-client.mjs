import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, openSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { DEFAULT_DAEMON_HOST, DEFAULT_DAEMON_PORT } from "./manifest.mjs";

const OXITONE_ROOT = fileURLToPath(new URL("../../../", import.meta.url));

export function resolvePluginCacheDir() {
  const override = process.env.OXITONE_ACE_CACHE_DIR?.trim();
  return override || join(homedir(), "Library", "Caches", "Oxitone", "Plugins", "ace-music-v1");
}

export function resolveModelCacheDir() {
  const override = process.env.OXITONE_ACE_MODELS_DIR?.trim();
  return override || join(homedir(), "Library", "Caches", "Oxitone", "Models", "ace-music-v1");
}

export function resolveAceMusicSubmoduleDir() {
  return join(OXITONE_ROOT, "vendor", "acemusic-mlx");
}

export function resolveNativeAceMusicBinary() {
  for (const key of ["OXITONE_ACE_NATIVE_BIN", "ACEMUSIC_MLX_BIN"]) {
    const envBin = process.env[key]?.trim();
    if (envBin && existsSync(envBin)) return envBin;
  }

  const candidates = [
    join(OXITONE_ROOT, "target", "release", "oxitone-acemusic-mlx"),
    join(OXITONE_ROOT, "target", "debug", "oxitone-acemusic-mlx"),
  ];
  for (const bin of candidates) {
    if (existsSync(bin)) return bin;
  }
  return null;
}

export function buildOxitoneAceMusicCrate() {
  const res = spawnSync("cargo", ["build", "--release", "-p", "oxitone-acemusic-mlx"], {
    cwd: OXITONE_ROOT,
    stdio: "inherit",
  });
  if (res.status !== 0) {
    throw new Error(`Failed to build oxitone-acemusic-mlx crate (exit ${res.status ?? 1})`);
  }
  const built = resolveNativeAceMusicBinary();
  if (!built) {
    throw new Error("oxitone-acemusic-mlx build succeeded but binary was not found in target/");
  }
  return built;
}

export function ensureNativeBinaryBuilt() {
  return resolveNativeAceMusicBinary() ?? buildOxitoneAceMusicCrate();
}

export function resolveDaemonUrl(customUrl) {
  if (customUrl) return customUrl.replace(/\/+$/, "");
  const envUrl = process.env.OXITONE_ACE_DAEMON_URL?.trim();
  if (envUrl) return envUrl.replace(/\/+$/, "");
  const host = process.env.OXITONE_ACE_HOST?.trim() || DEFAULT_DAEMON_HOST;
  const port = Number(process.env.OXITONE_ACE_PORT || DEFAULT_DAEMON_PORT);
  return `http://${host}:${port}`;
}

export async function checkDaemonHealth(baseUrl, timeoutMs = 1200) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(`${baseUrl}/health`, { signal: controller.signal });
    if (!response.ok) return null;
    return await response.json();
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

export async function ensureDaemonRunning(options = {}) {
  const baseUrl = resolveDaemonUrl(options.daemonUrl);
  const initial = await checkDaemonHealth(baseUrl);
  if (initial?.ok) return { baseUrl, health: initial, spawned: false };
  if (options.autoStart === false) {
    throw new Error(`ACE Music native daemon is not reachable at ${baseUrl}`);
  }

  const nativeBin = ensureNativeBinaryBuilt();
  const parsed = new URL(baseUrl);
  const cacheDir = resolvePluginCacheDir();
  mkdirSync(cacheDir, { recursive: true });
  const logFd = openSync(join(cacheDir, "daemon.log"), "a");

  const child = spawn(
    nativeBin,
    [
      "daemon",
      "--host",
      parsed.hostname,
      "--port",
      parsed.port || String(DEFAULT_DAEMON_PORT),
      "--models-dir",
      resolveModelCacheDir(),
    ],
    {
      cwd: OXITONE_ROOT,
      detached: true,
      stdio: ["ignore", logFd, logFd],
      env: process.env,
    },
  );
  child.unref();

  const deadline = Date.now() + (options.startupTimeoutMs ?? 15_000);
  while (Date.now() < deadline) {
    await new Promise((resolveDelay) => setTimeout(resolveDelay, 150));
    const health = await checkDaemonHealth(baseUrl);
    if (health?.ok) return { baseUrl, health, spawned: true };
  }
  throw new Error(
    `Timed out waiting for oxitone-acemusic-mlx daemon at ${baseUrl} (check ${join(cacheDir, "daemon.log")})`,
  );
}

export async function callDaemonJson(baseUrl, pathname, payload, timeoutMs = 30_000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(`${baseUrl}${pathname}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(payload ?? {}),
      signal: controller.signal,
    });
    const data = await response.json().catch(() => ({}));
    if (!response.ok) {
      throw new Error(data?.error || `Daemon HTTP ${response.status} on ${pathname}`);
    }
    return data;
  } finally {
    clearTimeout(timer);
  }
}
