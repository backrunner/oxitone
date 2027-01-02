import { randomBytes } from "node:crypto";
import { cp, link, lstat, mkdir, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import { basename, join, resolve } from "node:path";
import { installFromRegistry } from "./oxp/registry-install.js";
import { installNpm } from "./oxp/npm.js";
import process from "node:process";
import {
  checkOxpHost,
  dependencyFor,
  inspectOxp,
  loadProjectOxpManifest,
  readOxpManifestFast,
  resolveGlobalPluginDirs,
  withDependency,
} from "@oxitone/oxp";
import { ErrorCode, OxitoneError, type ProjectPluginDependency } from "@oxitone/protocol";

async function isSameRealPath(a: string, b: string): Promise<boolean> {
  try {
    return (await realpath(a)) === (await realpath(b));
  } catch {
    return false;
  }
}

function safeInstallFileName(sourcePath: string, pluginId: string): string {
  const base = basename(sourcePath);
  if (
    base.endsWith(".oxp") &&
    base.length > 4 &&
    !base.includes("/") &&
    !base.includes("\\") &&
    !base.includes("\0") &&
    base !== "..oxp"
  ) {
    return base;
  }
  return `${pluginId}.oxp`;
}

/** A file holding another version stays, because projects and finished parts may be locked to it. */
async function installPath(
  destDir: string,
  sourcePath: string,
  plugin: { pluginId: string; pluginVersion: string },
): Promise<string> {
  const path = join(destDir, safeInstallFileName(sourcePath, plugin.pluginId));
  if (await isSameRealPath(sourcePath, path)) return path;
  const occupant = await readOxpManifestFast(path).catch(() => undefined);
  const other = occupant?.manifest.plugin;
  return other?.pluginId === plugin.pluginId && other.pluginVersion !== plugin.pluginVersion
    ? join(destDir, `${plugin.pluginId}@${plugin.pluginVersion}.oxp`)
    : path;
}

function mergeTargetLocks(
  existing: ProjectPluginDependency | undefined,
  inspected: Awaited<ReturnType<typeof inspectOxp>>,
): ProjectPluginDependency["targets"] | undefined {
  if (!existing?.targets) return undefined;
  const samePackage = existing.sha256?.toLowerCase() === inspected.oxpSha256.toLowerCase();
  const next: NonNullable<ProjectPluginDependency["targets"]> = {};
  for (const [target, lock] of Object.entries(existing.targets)) {
    const manifestArt = inspected.manifest.targets[target as keyof typeof inspected.manifest.targets];
    if (manifestArt) {
      next[target as keyof typeof next] = { sha256: manifestArt.sha256 };
    } else if (samePackage && lock) {
      next[target as keyof typeof next] = lock;
    }
  }
  return Object.keys(next).length > 0 ? next : undefined;
}

export async function cmdInstall(args: string[], usage: () => never): Promise<void> {
  const source = args[0];
  if (!source || source.startsWith("-")) usage();
  let globalInstall = false;
  let projectRoot = process.cwd();
  let updateManifest = true;
  let registryName: string | undefined;
  for (let i = 1; i < args.length; i++) {
    if (args[i] === "--global" || args[i] === "-g") globalInstall = true;
    else if (args[i] === "--project") projectRoot = resolve(args[++i] ?? usage());
    else if (args[i] === "--source" && !registryName) {
      registryName = args[++i];
      if (!registryName || registryName.startsWith("-")) usage();
    } else if (args[i] === "--no-manifest") updateManifest = false;
    else usage();
  }
  const install = (path: string) =>
    installFile(path, globalInstall, projectRoot, updateManifest, !!registryName || source.startsWith("@"));
  if (registryName) return installFromRegistry(registryName, source, install);
  return source.startsWith("@") ? installNpm(source, install) : install(resolve(source));
}

async function installFile(
  sourcePath: string,
  globalInstall: boolean,
  projectRoot: string,
  updateManifest: boolean,
  immutable: boolean,
) {
  const inspected = await inspectOxp(sourcePath);
  checkOxpHost(inspected.manifest);
  const globalDir = resolveGlobalPluginDirs()[0];
  if (globalInstall && !globalDir) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "no global OXP plugin directory is configured");
  }
  const destDir = globalInstall ? globalDir! : join(projectRoot, "plugins");
  const existing = !globalInstall && updateManifest ? await loadProjectOxpManifest(projectRoot) : undefined;
  await mkdir(destDir, { recursive: true });
  if (!(await lstat(destDir)).isDirectory())
    throw new OxitoneError(ErrorCode.PluginInstallFailed, "Refusing a linked installation directory");
  const plugin = inspected.manifest.plugin;
  const destPath = immutable
    ? join(destDir, safeInstallFileName(sourcePath, plugin.pluginId))
    : await installPath(destDir, sourcePath, plugin);

  const manifestPath = join(projectRoot, "oxitone.json");
  const suffix = process.pid + "." + randomBytes(8).toString("hex");
  const manifestTemp = manifestPath + ".install." + suffix;
  const staging = destPath + ".install." + suffix;
  const previous = destPath + ".previous." + suffix;
  let moved = false;
  let published = false;
  try {
    if (existing) {
      const targets = mergeTargetLocks(dependencyFor(existing, plugin, "project"), inspected);
      const nextDep: ProjectPluginDependency = {
        version: `^${plugin.pluginVersion}`,
        scope: "project",
        sha256: inspected.oxpSha256,
        ...(targets ? { targets } : {}),
      };
      const next = withDependency(existing, plugin, nextDep);
      await writeFile(manifestTemp, JSON.stringify(next, null, 2) + "\n", { flag: "wx" });
    }
    if (!(await isSameRealPath(sourcePath, destPath))) {
      const st = await stat(sourcePath);
      await cp(sourcePath, staging, { recursive: st.isDirectory(), force: false, errorOnExist: true });
      if ((await inspectOxp(staging)).oxpSha256 !== inspected.oxpSha256)
        throw new OxitoneError(ErrorCode.SourceChanged, "OXP changed during installation");
      const destination = await lstat(destPath).catch((error: NodeJS.ErrnoException) => {
        if (error.code !== "ENOENT") throw error;
        return undefined;
      });
      if (immutable) {
        if (!destination) {
          await link(staging, destPath);
          published = true;
        } else if (!destination.isFile() || (await inspectOxp(destPath)).oxpSha256 !== inspected.oxpSha256) {
          throw new OxitoneError(ErrorCode.PluginTaskConflict, "A different build already occupies this version");
        }
      } else {
        if (destination) {
          if (destination.isSymbolicLink() || (await inspectOxp(destPath)).manifest.plugin.pluginId !== plugin.pluginId)
            throw new OxitoneError(ErrorCode.PluginTaskConflict, "OXP destination belongs to another package");
          await rename(destPath, previous);
          moved = true;
        }
        await rename(staging, destPath);
        published = true;
      }
    }
    if (existing) {
      if (JSON.stringify(await loadProjectOxpManifest(projectRoot)) !== JSON.stringify(existing)) {
        throw new OxitoneError(ErrorCode.SourceChanged, "Project manifest changed during installation");
      }
      await rename(manifestTemp, manifestPath);
    }
  } catch (error) {
    if (published && immutable) await rm(destPath);
    else if (published) await rename(destPath, staging);
    if (moved) await rename(previous, destPath);
    throw error;
  } finally {
    await rm(staging, { recursive: true, force: true });
    if (existing) await rm(manifestTemp, { force: true });
  }
  if (moved) await rm(previous, { recursive: true, force: true });
  console.log(
    JSON.stringify(
      {
        installed: destPath,
        scope: globalInstall ? "global" : "project",
        pluginId: plugin.pluginId,
        pluginVersion: plugin.pluginVersion,
        format: inspected.format,
        oxpSha256: inspected.oxpSha256,
      },
      null,
      2,
    ),
  );
}
