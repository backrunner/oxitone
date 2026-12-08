import { readFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import ts from "typescript";

interface TsconfigPaths {
  readonly baseDir: string;
  readonly entries: readonly { prefix: string; suffix: string; targets: readonly string[] }[];
}

const MAX_CACHE = 64;
const configCache = new Map<string, { text: string; parsed: TsconfigPaths | null }>();

async function loadNearestTsconfig(startDir: string): Promise<TsconfigPaths | null> {
  for (let dir = resolve(startDir); ; dir = dirname(dir)) {
    const filePath = join(dir, "tsconfig.json");
    let text: string;
    try {
      text = await readFile(filePath, "utf8");
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") {
        if (dir === dirname(dir)) return null;
        continue;
      }
      throw error;
    }
    const cached = configCache.get(filePath);
    if (cached && cached.text === text) return cached.parsed;
    const parsed = parsePaths(filePath, text);
    if (configCache.size >= MAX_CACHE) {
      const oldest = configCache.keys().next().value;
      if (oldest !== undefined) configCache.delete(oldest);
    }
    configCache.set(filePath, { text, parsed });
    return parsed;
  }
}

function parsePaths(filePath: string, text: string): TsconfigPaths | null {
  const { config, error } = ts.parseConfigFileTextToJson(filePath, text);
  if (error || typeof config !== "object" || config === null) return null;
  const compilerOptions = (config as { compilerOptions?: Record<string, unknown> }).compilerOptions;
  if (!compilerOptions || typeof compilerOptions !== "object") return null;
  const rawPaths = compilerOptions.paths;
  if (!rawPaths || typeof rawPaths !== "object") return null;
  const baseUrl = typeof compilerOptions.baseUrl === "string" ? compilerOptions.baseUrl : ".";
  const baseDir = resolve(dirname(filePath), baseUrl);
  const entries: { prefix: string; suffix: string; targets: string[] }[] = [];
  for (const [pattern, targetList] of Object.entries(rawPaths as Record<string, unknown>)) {
    if (!Array.isArray(targetList)) continue;
    const targets = targetList.filter((item): item is string => typeof item === "string");
    if (!targets.length) continue;
    const star = pattern.indexOf("*");
    if (star < 0) {
      entries.push({ prefix: pattern, suffix: "", targets });
    } else if (pattern.indexOf("*", star + 1) < 0) {
      entries.push({ prefix: pattern.slice(0, star), suffix: pattern.slice(star + 1), targets });
    }
  }
  entries.sort((a, b) => b.prefix.length - a.prefix.length);
  return entries.length ? { baseDir, entries } : null;
}

/** Expand a bare specifier against the nearest tsconfig.json compilerOptions.paths entries. */
export async function resolveTsconfigPathCandidates(specifier: string, resolveDir: string): Promise<string[]> {
  const config = await loadNearestTsconfig(resolveDir);
  if (!config) return [];
  const results: string[] = [];
  for (const entry of config.entries) {
    const exact = entry.suffix === "" && specifier === entry.prefix;
    const wildcard =
      specifier.length >= entry.prefix.length + entry.suffix.length &&
      specifier.startsWith(entry.prefix) &&
      specifier.endsWith(entry.suffix);
    if (!exact && !wildcard) continue;
    const matched = exact ? "" : specifier.slice(entry.prefix.length, specifier.length - entry.suffix.length);
    for (const target of entry.targets) {
      const substituted = target.includes("*") ? target.replace("*", matched) : target;
      results.push(resolve(config.baseDir, substituted));
    }
  }
  return results;
}
