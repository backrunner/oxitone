import { lstat, realpath, stat } from "node:fs/promises";
import { dirname, join } from "node:path";
import { generatorInstallManifestSchema } from "@oxitone/protocol";
import type { SourceRead } from "../files/read-set.js";
import { npmPackageName } from "../plugins/plugin-discovery.js";
import { sourceHash } from "../syntax/program.js";
import {
  addUserMcpServer,
  discoverUserGenerators,
  readStaticJson,
  removeUserMcpServer,
  resolveContainedGeneratorPath,
  toGeneratorCatalogEntry,
  userGeneratorsPath,
  type DiscoveredGenerator,
} from "./generator-user-config.js";

export { addUserMcpServer, removeUserMcpServer, userGeneratorsPath, type DiscoveredGenerator };

/** Static-JSON-only dual-scope discovery: user MCP config + project package dependencies. */
export async function discoverGenerators(
  root: string,
): Promise<{ generators: DiscoveredGenerator[]; reads: SourceRead[] }> {
  const user = await discoverUserGenerators(root);
  const generators: DiscoveredGenerator[] = [...user.generators];
  const reads: SourceRead[] = [...user.reads];

  const projectPath = join(root, "package.json");
  let project: { dependencies?: object; devDependencies?: object; optionalDependencies?: object };
  try {
    const input = await readStaticJson(projectPath);
    project = input.value as typeof project;
    reads.push(...input.reads);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return { generators, reads };
    throw error;
  }
  const names = Object.keys({
    ...project.dependencies,
    ...project.devDependencies,
    ...project.optionalDependencies,
  }).sort();
  for (const name of names.slice(0, 4096)) {
    if (!npmPackageName.test(name)) continue;
    let directory = root;
    let packagePath: string | undefined;
    while (true) {
      const candidate = join(directory, "node_modules", name, "package.json");
      try {
        await stat(candidate);
        packagePath = candidate;
        break;
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      }
      const parent = dirname(directory);
      if (parent === directory) break;
      directory = parent;
    }
    if (!packagePath) continue;
    const pkgInput = await readStaticJson(packagePath);
    const metadata = pkgInput.value as { version?: string; oxitone?: { generators?: unknown } };
    if (metadata.oxitone?.generators === undefined) continue;
    reads.push(...pkgInput.reads);
    try {
      if (typeof metadata.oxitone.generators !== "string") {
        throw new Error("oxitone.generators must name a static manifest file");
      }
      const packageRoot = await realpath(dirname(packagePath));
      const installPath = await resolveContainedGeneratorPath(packageRoot, metadata.oxitone.generators);
      const installed = await readStaticJson(installPath);
      const evidence = [...pkgInput.reads, ...installed.reads];
      reads.push(...installed.reads);
      const install = generatorInstallManifestSchema.parse(installed.value);
      for (const item of install.generators) {
        if (item.kind === "module") {
          try {
            const entryPath = await resolveContainedGeneratorPath(packageRoot, item.entry);
            if (!(await lstat(entryPath)).isFile()) throw new Error("generator module entry is missing");
            generators.push({
              manifest: item,
              entryPath,
              cwd: packageRoot,
              reads: evidence,
              entry: toGeneratorCatalogEntry("package", name, item, "ready"),
            });
          } catch (error) {
            generators.push({
              manifest: item,
              cwd: packageRoot,
              reads: evidence,
              entry: toGeneratorCatalogEntry("package", name, item, "invalid", String(error)),
            });
          }
        } else {
          const status = item.actions && item.actions.length > 0 ? "ready" : "uninspected";
          generators.push({
            manifest: item,
            cwd: packageRoot,
            reads: evidence,
            entry: toGeneratorCatalogEntry("package", name, item, status),
          });
        }
      }
    } catch (error) {
      generators.push({
        cwd: root,
        reads: pkgInput.reads,
        entry: {
          handle: sourceHash(packagePath),
          generatorId: name,
          version: String(metadata.version ?? "0.0.0"),
          displayName: name,
          vendor: "",
          scope: "package",
          transportKind: "module",
          endpointLabel: name,
          status: "invalid",
          diagnostic: String(error).slice(0, 2048),
          actions: [],
        },
      });
    }
    if (generators.length >= 4096) break;
  }
  return { generators, reads };
}
