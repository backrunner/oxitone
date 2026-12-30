import { existsSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { OnResolveArgs, PluginBuild } from "esbuild";
import { desktopCliRoot } from "./runtime.js";

const require = createRequire(import.meta.url);

/** Do not ask esbuild to scan the enclosing disk for tsconfig or package files outside the app. */
function bundledSdk(root: string, specifier: string, kind: OnResolveArgs["kind"]): string | undefined {
  const name = /^(oxitone|@oxitone\/[\w-]+)(?:\/|$)/.exec(specifier)?.[1];
  if (!name || !existsSync(join(root, "node_modules", name, "package.json"))) return;
  try {
    const path =
      kind === "require-call" || kind === "require-resolve"
        ? require.resolve(specifier)
        : fileURLToPath(import.meta.resolve(specifier));
    if (path.startsWith(join(root, "node_modules") + "/") && existsSync(path)) return path;
  } catch {
    // Keep the original project error, including its source location, for an unknown subpath.
  }
}

function collectFallbackDirs(): string[] {
  const dirs = new Set<string>([fileURLToPath(new URL("..", import.meta.url))]);
  try {
    dirs.add(dirname(require.resolve("oxitone/package.json")));
  } catch {
    /* Checkout fallback below handles monorepo layouts without hoisted oxitone. */
  }
  dirs.add(fileURLToPath(new URL("../../sdk", import.meta.url)));
  return [...dirs];
}

const workspaceFallbackDirs = desktopCliRoot ? [] : collectFallbackDirs();

/** Called only after resolution within the author's package scope failed. */
export async function sdkFallback(api: PluginBuild, { path, kind }: OnResolveArgs): Promise<string | undefined> {
  if (path !== "oxitone" && !path.startsWith("oxitone/") && !path.startsWith("@oxitone/")) return;
  if (desktopCliRoot) return bundledSdk(desktopCliRoot, path, kind);
  for (const resolveDir of workspaceFallbackDirs) {
    if (!existsSync(resolveDir)) continue;
    const fallback = await api.resolve(path, { resolveDir, kind, pluginData: { resolved: true } });
    if (!fallback.errors.length && fallback.path) return fallback.path;
  }
}
