import { existsSync, readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, extname, isAbsolute } from "node:path";
import { fileURLToPath } from "node:url";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";

interface BunRuntime {
  resolveSync(specifier: string, directory: string): string;
  Transpiler: new (options: { loader: string }) => {
    scanImports(source: Buffer): { path: string; kind: string }[];
  };
  plugin(plugin: {
    name: string;
    setup(builder: { onResolve(options: { filter: RegExp }, observe: (args: { path: string }) => void): void }): void;
  }): void;
}

/** Capture bytes before execution while leaving Bun's ESM, CommonJS and JSON loaders in control. */
export function trackBunModuleReads(bundle: string, record: (path: string, contents: Buffer) => void): () => void {
  const { Bun } = globalThis as unknown as { Bun: BunRuntime };
  const require = createRequire(import.meta.url);
  const seen = new Set(Object.keys(require.cache));
  const scanners = new Map<string, InstanceType<BunRuntime["Transpiler"]>>();
  function visit(path: string): void {
    if (!isAbsolute(path)) return;
    if (path.includes("?") && !existsSync(path)) path = path.slice(0, path.indexOf("?"));
    if (seen.has(path) || !statSync(path, { throwIfNoEntry: false })?.isFile()) return;
    const contents = readFileSync(path);
    seen.add(path);
    record(path, contents);
    const ext = extname(path);
    if (!/^\.(?:[cm]?[jt]s|[jt]sx)$/.test(ext)) return;
    const loader = ext === ".tsx" ? "tsx" : ext.endsWith("ts") ? "ts" : ext === ".js" || ext === ".jsx" ? "jsx" : "js";
    const scanner = scanners.get(loader) ?? new Bun.Transpiler({ loader });
    scanners.set(loader, scanner);
    // Bun skips onResolve for bare static imports. Scan those edges with its own parser and resolvers.
    for (const edge of scanner.scanImports(contents)) {
      if (edge.kind !== "import-statement") continue;
      let resolved: string;
      try {
        resolved = Bun.resolveSync(edge.path.startsWith("file:") ? fileURLToPath(edge.path) : edge.path, dirname(path));
      } catch {
        // Type-only and unused imports can disappear when Bun transpiles the module.
        continue;
      }
      visit(resolved.startsWith("file:") ? fileURLToPath(resolved) : resolved);
    }
  }
  visit(bundle);
  // CommonJS can compute a specifier at runtime. Observe the resolved file before
  // delegating to each original loader, including Bun's JSON and native loaders.
  for (const [extension, load] of Object.entries(require.extensions)) {
    if (!load) continue;
    require.extensions[extension] = (module, path) => {
      visit(path);
      return load(module, path);
    };
  }
  Bun.plugin({
    name: "oxitone-source-reads",
    setup(builder) {
      builder.onResolve({ filter: /^\// }, ({ path }) => {
        // Includes dynamic imports and absolute require() of native addons.
        visit(path);
      });
    },
  });
  return () => {
    for (const path of Object.keys(require.cache))
      if (isAbsolute(path) && !seen.has(path))
        throw new OxitoneError(ErrorCode.DraftInvalid, `Cannot verify dynamically loaded module: ${path}`);
  };
}
