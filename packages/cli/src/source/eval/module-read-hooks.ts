import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import * as moduleHooks from "node:module";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import type { SourceRead } from "../files/read-set.js";
import { trackBunModuleReads } from "./bun-module-reads.js";
import { runtime } from "../../runtime.js";
import { trackPackageManifests } from "../files/package-manifests.js";

export function trackModuleReads(bundle: string): { snapshot(): SourceRead[]; close?(): void } {
  const reads = new Map<string, SourceRead>();
  const manifests = trackPackageManifests(reads, dirname(bundle));
  function record(path: string, contents?: Buffer): void {
    if (reads.has(path)) return;
    if (reads.size >= 4096) throw new Error("source dependency budget exceeded");
    reads.set(path, {
      path,
      realPath: realpathSync(path),
      sha256: createHash("sha256")
        .update(contents ?? readFileSync(path))
        .digest("hex"),
    });
  }
  function observe(path: string, contents?: Buffer): void {
    manifests(path);
    if (path !== bundle) record(path, contents);
  }
  if (runtime === "bun") {
    const verify = trackBunModuleReads(bundle, observe);
    // Bun's plugin belongs to this single-use process, which exits after evaluation.
    return {
      snapshot() {
        verify();
        return [...reads.values()];
      },
    };
  }
  const options: moduleHooks.RegisterHooksOptions = {
    resolve(specifier, context, next) {
      if (context.parentURL?.startsWith("file:")) manifests(fileURLToPath(context.parentURL));
      const result = next(specifier, context);
      if (result.url.startsWith("file:")) {
        const path = fileURLToPath(result.url);
        if (runtime === "deno") observe(path);
        else manifests(path);
      }
      return result;
    },
  };
  // Deno's CommonJS bridge chooses its native JSON loader when there is no load hook.
  if (runtime === "node")
    options.load = (url, context, next) => {
      if (url.startsWith("file:") && fileURLToPath(url) !== bundle) record(fileURLToPath(url));
      return next(url, context);
    };
  const hooks = moduleHooks.registerHooks(options);
  return { snapshot: () => [...reads.values()], close: () => hooks.deregister() };
}
