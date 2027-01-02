import { posix } from "node:path";
import type { SourceProjectConfig } from "@oxitone/protocol";
import { buildOutput, invalid, pathParts, type ArchiveEntry } from "./format.js";

type Selection = "include" | "directory" | "skip";

/**
 * A project may deliberately install OXP files in its build output. Keep only
 * a declared package and its parent folders. Never discover or load plugins
 * here: packing must also work on a different architecture.
 */
export class ProjectPackages {
  private readonly searches = new Set(["plugins"]);
  private readonly explicit = new Set<string>();
  private readonly branches = new Set<string>();

  constructor(config?: SourceProjectConfig) {
    for (const dir of config?.plugins?.directories ?? []) {
      const path = posix.normalize(dir).replace(/\/$/, "");
      this.searches.add(path);
      this.remember(path);
    }
    for (const dep of Object.values(config?.plugins?.dependencies ?? {}).flat()) {
      if (!dep.path || dep.scope === "global") continue;
      const path = posix.normalize(dep.path).replace(/\/$/, "");
      if (!path.endsWith(".oxp")) continue;
      this.explicit.add(path);
      this.remember(posix.dirname(path));
    }
  }

  private remember(dir: string): void {
    if (!pathParts(dir).some(buildOutput)) return;
    while (dir !== "." && !this.branches.has(dir)) {
      this.branches.add(dir);
      dir = posix.dirname(dir);
    }
  }

  select(path: string): Selection {
    const parts = path.split("/");
    if (!parts.some(buildOutput)) return "include";
    for (let i = 0; i < parts.length; i++) {
      if (!parts[i]!.endsWith(".oxp")) continue;
      const bundle = parts.slice(0, i + 1).join("/");
      if (this.explicit.has(bundle) || this.searches.has(posix.dirname(bundle))) return "include";
    }
    return this.branches.has(path) ? "directory" : "skip";
  }

  validate(entries: readonly ArchiveEntry[]) {
    for (const entry of entries) {
      const selection = this.select(entry.path);
      if (selection === "skip" || (selection === "directory" && entry.kind !== "directory"))
        invalid("undeclared build output: " + entry.path);
    }
  }
}
