import { randomBytes } from "node:crypto";
import { cp, mkdir, readFile, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import { basename, join, resolve } from "node:path";
import process from "node:process";
import { inspectOxp, resolveGlobalPluginDirs } from "@oxitone/oxp";
import {
  ErrorCode,
  OxitoneError,
  sourceProjectConfigSchema,
  type ProjectPluginDependency,
  type SourceProjectConfig,
} from "@oxitone/protocol";

export async function readProjectConfig(projectRoot: string): Promise<SourceProjectConfig | undefined> {
  const manifestPath = join(projectRoot, "oxitone.json");
  let raw: string;
  try {
    raw = await readFile(manifestPath, "utf8");
  } catch (err) {
    if ((err as NodeJS.ErrnoException)?.code === "ENOENT") return undefined;
    throw err;
  }
  let parsedJson: unknown;
  try {
    parsedJson = JSON.parse(raw);
  } catch (err) {
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      `invalid oxitone.json: ${err instanceof Error ? err.message : String(err)}`,
    );
  }
  const parsed = sourceProjectConfigSchema.safeParse(parsedJson);
  if (!parsed.success) {
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      `invalid oxitone.json: ${parsed.error.issues[0]?.message ?? parsed.error.message}`,
    );
  }
  return parsed.data;
}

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
  for (let i = 1; i < args.length; i++) {
    if (args[i] === "--global" || args[i] === "-g") globalInstall = true;
    else if (args[i] === "--project") projectRoot = resolve(args[++i] ?? usage());
    else if (args[i] === "--no-manifest") updateManifest = false;
    else usage();
  }
  const sourcePath = resolve(source);
  const inspected = await inspectOxp(sourcePath);
  const globalDir = resolveGlobalPluginDirs()[0];
  if (globalInstall && !globalDir) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "no global OXP plugin directory is configured");
  }
  const destDir = globalInstall ? globalDir! : join(projectRoot, "plugins");
  await mkdir(destDir, { recursive: true });
  const fileName = safeInstallFileName(sourcePath, inspected.manifest.plugin.pluginId);
  const destPath = join(destDir, fileName);

  if (!(await isSameRealPath(sourcePath, destPath))) {
    const st = await stat(sourcePath);
    const staging = `${destPath}.install.${process.pid}.${randomBytes(8).toString("hex")}`;
    try {
      await cp(sourcePath, staging, { recursive: st.isDirectory(), force: true, errorOnExist: true });
      await rm(destPath, { recursive: true, force: true });
      await rename(staging, destPath);
    } catch (err) {
      await rm(staging, { recursive: true, force: true }).catch(() => {});
      throw err;
    }
  }

  if (!globalInstall && updateManifest) {
    const manifestPath = join(projectRoot, "oxitone.json");
    const existing = await readProjectConfig(projectRoot);
    if (existing) {
      const pluginId = inspected.manifest.plugin.pluginId;
      const existingDep = existing.plugins?.dependencies?.[pluginId];
      const mergedTargets = mergeTargetLocks(existingDep, inspected);
      const nextDep: ProjectPluginDependency = {
        version: `^${inspected.manifest.plugin.pluginVersion}`,
        scope: "project",
        sha256: inspected.oxpSha256,
        ...(mergedTargets ? { targets: mergedTargets } : {}),
      };
      const next: SourceProjectConfig = {
        ...existing,
        plugins: {
          ...existing.plugins,
          dependencies: {
            ...existing.plugins?.dependencies,
            [pluginId]: nextDep,
          },
        },
      };
      await writeFile(manifestPath, `${JSON.stringify(next, null, 2)}\n`, "utf8");
    }
  }
  console.log(
    JSON.stringify(
      {
        installed: destPath,
        scope: globalInstall ? "global" : "project",
        pluginId: inspected.manifest.plugin.pluginId,
        pluginVersion: inspected.manifest.plugin.pluginVersion,
        format: inspected.format,
        oxpSha256: inspected.oxpSha256,
      },
      null,
      2,
    ),
  );
}
