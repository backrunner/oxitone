import { createHash } from "node:crypto";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import type { SourceRead } from "./read-set.js";

export const packageManifests = [
  "package.json",
  "pnpm-lock.yaml",
  "package-lock.json",
  "yarn.lock",
  "bun.lock",
  "bun.lockb",
  "deno.json",
  "deno.jsonc",
  "deno.lock",
];

/** Record both presence and absence once per directory during a single evaluation. */
export function trackPackageManifests(reads: Map<string, SourceRead>, temporaryDirectory?: string) {
  const directories = new Set<string>();
  return (path: string): void => {
    for (let parent = dirname(path); !directories.has(parent); parent = dirname(parent)) {
      directories.add(parent);
      const realParent = realpathSync(parent);
      for (const name of packageManifests) {
        const candidate = join(parent, name);
        if (reads.has(candidate)) continue;
        if (reads.size >= 4096) throw new Error("source dependency budget exceeded");
        if (existsSync(candidate)) {
          reads.set(candidate, {
            path: candidate,
            realPath: realpathSync(candidate),
            sha256: createHash("sha256").update(readFileSync(candidate)).digest("hex"),
          });
        } else if (parent !== temporaryDirectory) {
          reads.set(candidate, { path: candidate, realPath: join(realParent, name), sha256: null });
        }
      }
    }
  };
}
