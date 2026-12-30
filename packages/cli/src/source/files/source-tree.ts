import { readdirSync, type Dirent } from "node:fs";
import { readdir } from "node:fs/promises";
import { isAbsolute, join, relative, resolve, sep } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";

const excluded = new Set([
  "node_modules",
  ".pnpm",
  ".yarn",
  ".git",
  "dist",
  "target",
  "build",
  "native-generated",
  ".oxitone-source-save",
]);

export function generatedPath(path: string): boolean {
  return path.split(/[\\/]/).some((part) => excluded.has(part.toLowerCase()));
}

export function insideOrEqual(root: string, path: string): boolean {
  const rel = relative(root, path);
  return rel === "" || (rel !== ".." && !rel.startsWith(".." + sep) && !isAbsolute(rel));
}

export type SourceDirectories = ReadonlyMap<string, ReadonlySet<string>>;

function candidate(entry: Dirent): boolean {
  if (excluded.has(entry.name.toLowerCase())) return false;
  return (
    entry.isDirectory() || ((entry.isFile() || entry.isSymbolicLink()) && /(?<!\.d)\.(?:ts|mts)$/.test(entry.name))
  );
}

/** An atomic rename can report only a transient name. Compare the final directory listing. */
export function hasNewSourceEntries(directory: string, previous: ReadonlySet<string>): boolean {
  try {
    return readdirSync(directory, { withFileTypes: true }).some(
      (entry) => candidate(entry) && !previous.has(entry.name),
    );
  } catch {
    // A fresh scan reports real I/O failures and handles a removed directory.
    return true;
  }
}

/** Same source boundary at open and during external editing. Do not traverse directory links. */
export async function scanSourceTree(roots: readonly string[], exclude: readonly string[] = []) {
  const excludedPaths = exclude.map((item) => resolve(item));
  const candidates = new Set<string>();
  const directories = new Map<string, ReadonlySet<string>>();
  const visit = async (directory: string, root: string): Promise<void> => {
    if (directories.has(directory) || excludedPaths.some((item) => insideOrEqual(item, directory))) return;
    let entries;
    try {
      entries = await readdir(directory, { withFileTypes: true });
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return;
      throw error;
    }
    if (directory !== root && entries.some((entry) => entry.name === "package.json")) return;
    const names = new Set<string>();
    directories.set(directory, names);
    for (const entry of entries) {
      if (!candidate(entry)) continue;
      names.add(entry.name);
      const path = join(directory, entry.name);
      if (excludedPaths.some((item) => insideOrEqual(item, path))) continue;
      if (entry.isDirectory()) await visit(path, root);
      else candidates.add(path);
      if (candidates.size > 4096) throw new OxitoneError(ErrorCode.BudgetExceeded, "project exceeds 4096 source files");
    }
  };
  for (const input of roots) {
    const root = resolve(input);
    await visit(root, root);
  }
  return { candidates, directories };
}
