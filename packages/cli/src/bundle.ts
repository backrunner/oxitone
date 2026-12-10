import { existsSync } from "node:fs";
import { createRequire, isBuiltin } from "node:module";
import { readFile, mkdir, rename, rm, writeFile } from "node:fs/promises";
import { dirname, extname, isAbsolute, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { build, context, transform, type BuildOptions, type BuildResult, type Loader, type Plugin } from "esbuild";
import { runtime } from "./runtime.js";

function collectFallbackDirs(): string[] {
  const dirs = new Set<string>([fileURLToPath(new URL("..", import.meta.url))]);
  try {
    const sdkPackage = createRequire(import.meta.url).resolve("oxitone/package.json");
    dirs.add(dirname(sdkPackage));
  } catch {
    /* Checkout fallback below handles monorepo layouts without hoisted oxitone. */
  }
  dirs.add(fileURLToPath(new URL("../../sdk", import.meta.url)));
  return [...dirs];
}

const workspaceFallbackDirs = collectFallbackDirs();

function isOxitoneSpecifier(specifier: string): boolean {
  return specifier === "oxitone" || specifier.startsWith("oxitone/") || specifier.startsWith("@oxitone/");
}

/** Inline local modules, preserving each module's source-relative asset URLs. */
export interface ProjectSourceLoader {
  /** Return a draft or the exact disk text, and record its read evidence before transformation. */
  read(path: string): Promise<string>;
  /** Resolve enrolled drafts with the same precedence as saved TypeScript modules. */
  resolveLocal?(specifier: string, directory: string, diskPath?: string): Promise<string | undefined>;
  /** Resolve tsconfig paths or package subpath aliases pointing to owned project modules. */
  resolveAlias?(specifier: string, directory: string, diskPath?: string): Promise<string | undefined>;
}
export function projectBuildOptions(entry: string, sourceLoader?: ProjectSourceLoader): BuildOptions {
  const sources: Plugin = {
    name: "oxitone-project-sources",
    setup(api) {
      if (sourceLoader?.resolveLocal)
        api.onResolve({ filter: /^(?:\.{1,2}\/|\/)/ }, async (args) => {
          if (args.pluginData?.resolved || args.kind === "entry-point") return;
          const found = await api.resolve(args.path, {
            importer: args.importer,
            resolveDir: args.resolveDir,
            kind: args.kind,
            pluginData: { resolved: true },
          });
          const path = await sourceLoader.resolveLocal!(
            args.path,
            args.resolveDir,
            found.errors.length ? undefined : found.path,
          );
          return path ? { path } : found;
        });
      api.onResolve({ filter: /^[^./]|^#/ }, async (args) => {
        if (args.pluginData?.resolved || args.kind === "entry-point" || isAbsolute(args.path)) return;
        if (
          isBuiltin(args.path) ||
          args.path.startsWith("file:") ||
          (runtime === "deno" && args.path.startsWith("npm:")) ||
          (runtime === "bun" && (args.path === "bun" || args.path.startsWith("bun:")))
        )
          return { path: args.path, external: true };
        // Resolve in the author's package scope, using esbuild's ESM export conditions.
        let found = await api.resolve(args.path, {
          importer: args.importer,
          resolveDir: args.resolveDir,
          kind: args.kind,
          pluginData: { resolved: true },
        });
        // Standalone projects outside a checkout can use the globally installed CLI's SDK.
        if (found.errors.length && isOxitoneSpecifier(args.path)) {
          for (const resolveDir of workspaceFallbackDirs) {
            if (!existsSync(resolveDir)) continue;
            const fallback = await api.resolve(args.path, {
              resolveDir,
              kind: args.kind,
              pluginData: { resolved: true },
            });
            if (!fallback.errors.length && fallback.path) {
              found = fallback;
              break;
            }
          }
        }
        if (sourceLoader?.resolveAlias) {
          const aliasPath = await sourceLoader.resolveAlias(
            args.path,
            args.resolveDir,
            found.errors.length ? undefined : found.path,
          );
          if (aliasPath) return { path: aliasPath };
        }
        if (found.errors.length) return { errors: found.errors };
        if (!found.path) return { errors: [{ text: `Cannot resolve ${args.path}` }] };
        // Inline local TypeScript modules (e.g. tsconfig.json paths) and subpath imports so Node
        // executes transpiled ESM and preserves source URLs and read evidence.
        const isLocalTs = /\.[cm]?tsx?$/.test(found.path) && !found.path.split(/[\\/]/).includes("node_modules");
        return args.path.startsWith("#") || isLocalTs || (runtime === "deno" && /\.[cm]?tsx?$/.test(found.path))
          ? { path: found.path }
          : { path: pathToFileURL(found.path).href, external: true };
      });
      api.onLoad({ filter: /\.(?:[cm]?[jt]sx?|json)$/ }, async (args) => {
        if (extname(args.path) === ".json")
          return {
            contents: await (sourceLoader ? sourceLoader.read(args.path) : readFile(args.path, "utf8")),
            loader: "json",
          };
        const suffix = extname(args.path);
        const loader: Loader = suffix.endsWith("tsx")
          ? "tsx"
          : suffix.endsWith("jsx")
            ? "jsx"
            : suffix.includes("t")
              ? "ts"
              : "js";
        const result = await transform(
          await (sourceLoader ? sourceLoader.read(args.path) : readFile(args.path, "utf8")),
          {
            loader,
            sourcefile: args.path,
            format: "esm",
            target: "es2022",
            sourcemap: "inline",
            define: {
              "import.meta.url": JSON.stringify(pathToFileURL(args.path).href),
              "import.meta.dirname": JSON.stringify(dirname(args.path)),
              "import.meta.filename": JSON.stringify(args.path),
            },
          },
        );
        return { contents: result.code, loader: "js", resolveDir: dirname(args.path), watchFiles: [args.path] };
      });
    },
  };
  return {
    absWorkingDir: dirname(resolve(entry)),
    entryPoints: [resolve(entry)],
    bundle: true,
    splitting: false,
    write: false,
    platform: "node",
    format: "esm",
    target: "es2022",
    ...(runtime === "node" ? {} : { conditions: [runtime, "module"] }),
    sourcemap: "inline",
    metafile: true,
    logLevel: "silent",
    outfile: "project.mjs",
    plugins: [sources],
  };
}

export function bundleCode(result: BuildResult, entry: string, assetBaseDir = dirname(resolve(entry))): string {
  if (result.outputFiles?.length !== 1) throw new Error("Project build must produce exactly one JavaScript file");
  const code = result.outputFiles[0]!.text;
  const hasOrigin = Object.values(result.metafile!.outputs).some((o) => o.exports.includes("__oxitoneSourceDirectory"));
  return hasOrigin
    ? code
    : `${code}\nexport const __oxitoneSourceDirectory = ${JSON.stringify(resolve(assetBaseDir))};\n`;
}

/** Publish only a successful complete bundle; failed rebuilds leave the previous file intact. */
export async function writeBundle(path: string, text: string): Promise<void> {
  await mkdir(dirname(path), { recursive: true });
  const temporary = `${path}.${process.pid}.tmp`;
  try {
    await writeFile(temporary, text);
    await rename(temporary, path);
  } finally {
    await rm(temporary, { force: true });
  }
}

export async function bundleProject(
  entry: string,
  output: string,
  watch = false,
  assetBaseDir?: string,
): Promise<void> {
  entry = resolve(entry);
  output = resolve(output);
  if (entry === output || !output.endsWith(".mjs")) throw new Error("Build output must be a separate .mjs file");
  const options = projectBuildOptions(entry);
  options.outfile = output;
  const publish = async (result: Awaited<ReturnType<typeof build>>) => {
    // Do not let an explicit output overwrite any dependency of the project.
    if (Object.keys(result.metafile!.inputs).some((path) => resolve(options.absWorkingDir!, path) === output)) {
      throw new Error("Build output cannot overwrite an imported source file");
    }
    await writeBundle(output, bundleCode(result, entry, assetBaseDir));
    console.error(`Oxitone build · ${output}`);
  };
  if (!watch) {
    await publish(await build(options));
    return;
  }
  options.plugins!.push({
    name: "oxitone-build-output",
    setup(api) {
      api.onEnd(async (result) => {
        if (result.errors.length) console.error(`[PreviewBuildFailed] ${result.errors[0]!.text}`);
        else {
          try {
            await publish(result);
          } catch (error) {
            console.error(String(error));
          }
        }
      });
    },
  });
  const builder = await context(options);
  try {
    await builder.watch();
    await new Promise<void>((done) => {
      const stop = () => {
        process.off("SIGINT", stop);
        process.off("SIGTERM", stop);
        done();
      };
      process.once("SIGINT", stop);
      process.once("SIGTERM", stop);
    });
  } finally {
    await builder.dispose();
  }
}
