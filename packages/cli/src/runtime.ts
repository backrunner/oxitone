import { existsSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname } from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

export const runtime = process.versions.bun ? "bun" : process.versions.deno ? "deno" : "node";

// The staged CLI and all of its runtime dependencies live inside this single package tree.
const cliRoot = dirname(dirname(fileURLToPath(import.meta.url)));
export const desktopCliRoot = cliRoot.endsWith(".app/Contents/Resources/cli") ? cliRoot : undefined;

const require = createRequire(import.meta.url);
const permissions = ["read", "write", "env", "ffi", "run", "sys", "net", "import"] as const;
interface DenoPermissionQuery {
  name: (typeof permissions)[number];
  path?: string;
}

function denoWorkerFlags(directories: string[]): string[] {
  const { Deno } = globalThis as unknown as {
    Deno: { permissions: { querySync(query: DenoPermissionQuery): { state: string; partial: boolean } } };
  };
  const granted = (query: DenoPermissionQuery) => {
    const result = Deno.permissions.querySync(query);
    return result.state === "granted" && !result.partial;
  };
  // Deno's node:child_process otherwise starts process.execPath with --allow-all.
  // Forward complete grants and explicitly authorized project/worker directories.
  const flags = ["run", "--node-modules-dir=manual", "--no-lock", "--no-prompt"];
  for (const name of permissions) {
    if (granted({ name })) flags.push(`--allow-${name}`);
    else if (name === "read" || name === "write" || name === "ffi") {
      const paths = directories.filter((path) => granted({ name, path }));
      if (paths.length) flags.push(`--allow-${name}=${paths.map((path) => path.replaceAll(",", ",,")).join(",")}`);
      else flags.push(`--deny-${name}`);
    } else flags.push(`--deny-${name}`);
  }
  return flags;
}

/** Execute a disposable worker using the same runtime that launched the CLI. */
export function workerArguments(
  worker: URL,
  bundle: string,
  argument: string,
  cwd: string,
  directories: string[] = [],
): string[] {
  const built = fileURLToPath(worker);
  const path = existsSync(built) ? built : built.replace(/\.js$/, ".ts");
  if (runtime === "deno") {
    // A file entry selects the installed CLI's Deno workspace. A location-independent
    // entry selects the author's cwd, including its npm: packages and deno.json.
    const entry = "data:text/javascript," + encodeURIComponent(`import ${JSON.stringify(pathToFileURL(path).href)}`);
    return [...denoWorkerFlags([cwd, dirname(bundle), dirname(path), ...directories]), entry, bundle, argument];
  }
  const flags = runtime === "node" && path.endsWith(".ts") ? ["--import", require.resolve("tsx")] : [];
  return [...flags, path, bundle, argument];
}

/** Only Node needs a loader to execute the project's external TypeScript dependencies. */
export async function enableProjectTypeScript(): Promise<void> {
  if (runtime === "node") await import(pathToFileURL(require.resolve("tsx")).href);
}
