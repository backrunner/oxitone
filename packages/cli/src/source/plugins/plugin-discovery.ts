import { readFile, realpath, stat } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { OXP_HOST_VERSION } from "@oxitone/oxp";
import {
  pluginInstallManifestSchema,
  supportsPluginHost,
  pluginHostRange,
  ErrorCode,
  OxitoneError,
  type PluginCatalogEntry,
  type PluginManifest,
  type RegisterOxpOptions,
  type RegisterPluginOptions,
  type Vst3Source,
} from "@oxitone/protocol";
import { captureSourceReads, type SourceRead } from "../files/read-set.js";
import { sourceHash } from "../syntax/program.js";
import { discoverOxpCatalogPlugins } from "./oxp-discovery.js";
import { discoverVst3PackagePlugin } from "./vst3-discovery.js";

export interface DiscoveredPlugin {
  vst3Info?: import("@oxitone/protocol").Vst3Info;
  entry: PluginCatalogEntry;
  registration?: RegisterPluginOptions;
  oxpRegistration?: RegisterOxpOptions;
  vst3Source?: Vst3Source;
  sourceLibraryPath?: string;
  reads: SourceRead[];
}
const contained = (root: string, path: string) => {
  const suffix = relative(root, path);
  return !isAbsolute(suffix) && suffix !== ".." && !suffix.startsWith("../");
};

export function hostAvailability(manifest: PluginManifest) {
  const hostRange = pluginHostRange(manifest);
  return supportsPluginHost(manifest, OXP_HOST_VERSION)
    ? { hostRange }
    : {
        hostRange,
        availability: "unsupported" as const,
        diagnostic: `Requires Oxitone ${hostRange} (current ${OXP_HOST_VERSION})`,
      };
}
export const npmPackageName = /^(?:@[a-z0-9][a-z0-9._-]*\/)?[a-z0-9][a-z0-9._-]*$/;
async function json(path: string): Promise<{ value: unknown; reads: SourceRead[] }> {
  const info = await stat(path);
  if (!info.isFile() || info.size > 1024 * 1024)
    throw new OxitoneError(ErrorCode.BudgetExceeded, "plugin metadata exceeds 1 MiB");
  const reads = await captureSourceReads([path]);
  const text = await readFile(path, "utf8");
  if (sourceHash(text) !== reads[0]!.sha256)
    throw new OxitoneError(ErrorCode.SourceChanged, "plugin metadata changed while reading");
  return { value: JSON.parse(text), reads };
}
async function metadataPath(root: string, path: string): Promise<string> {
  const candidate = resolve(root, path);
  if (isAbsolute(path) || !contained(root, candidate) || !contained(root, await realpath(candidate))) {
    throw new OxitoneError(ErrorCode.PluginManifestMismatch, "plugin metadata path escapes its package");
  }
  return candidate;
}

async function resolveInstalledPackage(startDir: string, name: string): Promise<string | undefined> {
  if (!npmPackageName.test(name)) return undefined;
  let directory = startDir;
  while (true) {
    const candidate = join(directory, "node_modules", name, "package.json");
    try {
      await stat(candidate);
      return candidate;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
    const parent = dirname(directory);
    if (parent === directory) return undefined;
    directory = parent;
  }
}

/** Discover declared npm `oxitone.plugins`, project-local `.oxp`, and global `.oxp` plugins. Never `dlopen`. */
export async function discoverProjectPlugins(
  root: string,
  files?: ReadonlyMap<string, string>,
): Promise<{
  plugins: DiscoveredPlugin[];
  reads: SourceRead[];
  policy?: NonNullable<import("@oxitone/protocol").EngineOptions["allowPlugins"]>;
  loadBuiltins?: boolean;
}> {
  const oxp = await discoverOxpCatalogPlugins(root, files);
  const projectPath = join(root, "package.json");
  let project: { dependencies?: object; devDependencies?: object; optionalDependencies?: object };
  const reads: SourceRead[] = [...oxp.reads];
  try {
    const input = await json(projectPath);
    project = input.value as typeof project;
    reads.push(...input.reads);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT")
      return {
        plugins: oxp.plugins,
        reads,
        ...(oxp.policy ? { policy: oxp.policy } : {}),
        ...(oxp.loadBuiltins !== undefined ? { loadBuiltins: oxp.loadBuiltins } : {}),
      };
    throw error;
  }
  const names = Object.keys({
    ...project.dependencies,
    ...project.devDependencies,
    ...project.optionalDependencies,
  }).sort();
  if (names.length > 4096)
    throw new OxitoneError(ErrorCode.BudgetExceeded, "plugin discovery dependency budget exceeded");
  const plugins: DiscoveredPlugin[] = [...oxp.plugins];
  for (const name of names) {
    const packagePath = await resolveInstalledPackage(root, name);
    if (!packagePath) continue; // An absent arbitrary npm dependency is not necessarily an audio plugin.
    const input = await json(packagePath);
    const metadata = input.value as { version?: string; oxitone?: { plugins?: unknown } };
    if (metadata.oxitone?.plugins === undefined) continue;
    const packageReads = input.reads;
    reads.push(...packageReads);
    const identity = {
      source: "package" as const,
      packageName: name,
      packageVersion: String(metadata.version ?? "unknown"),
    };
    try {
      if (typeof metadata.oxitone.plugins !== "string")
        throw new Error("oxitone.plugins must name a static manifest file");
      const packageRoot = await realpath(dirname(packagePath));
      const installPath = await metadataPath(packageRoot, metadata.oxitone.plugins);
      const installed = await json(installPath);
      const evidence = [...packageReads, ...installed.reads];
      reads.push(...installed.reads);
      const install = pluginInstallManifestSchema.parse(installed.value);
      for (const plugin of install.plugins) {
        const platform = plugin.platforms[`${process.platform}-${process.arch}`];
        const entry: PluginCatalogEntry = {
          ...identity,
          handle: sourceHash(
            `${packagePath}:${plugin.manifest.pluginId}:${plugin.manifest.pluginVersion}:${JSON.stringify(plugin)}`,
          ),
          pluginId: plugin.manifest.pluginId,
          pluginVersion: plugin.manifest.pluginVersion,
          displayName: plugin.displayName,
          vendor: plugin.vendor,
          kind: plugin.manifest.kind,
          availability: platform ? "available" : "unsupported",
          ...hostAvailability(plugin.manifest),
          validation: "unverified",
          parameters: plugin.manifest.parameters,
          usages: [],
          ...(plugin.license ? { license: plugin.license } : {}),
        };
        if (!platform || entry.availability !== "available") {
          plugins.push({ entry, reads: evidence });
          continue;
        }
        try {
          let libraryBase = packageRoot;
          let sourceBase = dirname(packagePath);
          const itemEvidence = [...evidence];
          if (platform.package !== undefined) {
            if (!npmPackageName.test(platform.package))
              throw new Error(`invalid platform package name ${platform.package}`);
            const platformPkgPath =
              (await resolveInstalledPackage(packageRoot, platform.package)) ??
              (await resolveInstalledPackage(root, platform.package));
            if (!platformPkgPath) throw new Error(`platform package ${platform.package} is not installed`);
            const platformMeta = await json(platformPkgPath);
            itemEvidence.push(...platformMeta.reads);
            reads.push(...platformMeta.reads);
            libraryBase = await realpath(dirname(platformPkgPath));
            sourceBase = dirname(platformPkgPath);
          }
          const libraryPath = await metadataPath(libraryBase, platform.library);
          if (!(await stat(libraryPath)).isFile()) throw new Error("plugin library is not a regular file");
          entry.libraryPath = libraryPath;
          entry.sha256 = platform.sha256;
          plugins.push({
            entry,
            reads: itemEvidence,
            sourceLibraryPath: resolve(sourceBase, platform.library),
            registration: { libraryPath, expectedHash: platform.sha256, manifest: plugin.manifest },
          });
        } catch (error) {
          entry.availability = "missing";
          entry.diagnostic = String(error);
          plugins.push({ entry, reads: evidence });
        }
      }
      for (const plugin of install.vst3 ?? []) {
        const vst3 = await discoverVst3PackagePlugin(plugin, packageRoot, packagePath, evidence, identity);
        if (vst3) plugins.push(vst3);
      }
    } catch (error) {
      plugins.push({
        reads: packageReads,
        entry: {
          ...identity,
          handle: sourceHash(packagePath),
          pluginId: name,
          pluginVersion: identity.packageVersion,
          displayName: name,
          vendor: "",
          kind: "unknown",
          availability: "invalid",
          validation: "unverified",
          diagnostic: String(error),
          parameters: [],
          usages: [],
        },
      });
    }
    if (plugins.length > 4096) throw new OxitoneError(ErrorCode.BudgetExceeded, "plugin catalog exceeds 4096 entries");
  }
  return {
    plugins,
    reads,
    ...(oxp.policy ? { policy: oxp.policy } : {}),
    ...(oxp.loadBuiltins !== undefined ? { loadBuiltins: oxp.loadBuiltins } : {}),
  };
}
