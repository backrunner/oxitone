import { readdir, realpath } from "node:fs/promises";
import { homedir } from "node:os";
import { delimiter, isAbsolute, join, relative, resolve } from "node:path";
import {
  ErrorCode,
  type OxpManifest,
  type OxpPackageFormat,
  type ProjectPluginDependency,
  type RegisterOxpOptions,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import { compareUtf8, currentTargetId, oxpError, selectOxpTarget } from "./format.js";
import { inspectOxp, readOxpManifestFast } from "./package.js";
import { compareSemver, matchesVersionRange, parseSemver, validateVersionRange, type ParsedSemver } from "./semver.js";

export { matchesVersionRange } from "./semver.js";

export type OxpOrigin = "project" | "global";

export interface DiscoveredOxp {
  path: string;
  format: OxpPackageFormat;
  origin: OxpOrigin;
  manifest: OxpManifest;
}

export interface ResolvedOxpDependency {
  pluginId: string;
  pluginVersion: string;
  path: string;
  format: OxpPackageFormat;
  origin: OxpOrigin;
  oxpSha256: string;
  manifest: OxpManifest;
  registerOptions: RegisterOxpOptions;
}

function isInsideDir(root: string, target: string): boolean {
  const rel = relative(root, target);
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
}

function resolveContainedProjectPath(projectRoot: string, relPath: string, label: string): string {
  if (
    relPath.includes("\0") ||
    isAbsolute(relPath) ||
    relPath.startsWith("/") ||
    relPath.startsWith("\\") ||
    /^[A-Za-z]:/.test(relPath)
  ) {
    throw oxpError(`${label} must be relative to project root: ${JSON.stringify(relPath)}`, ErrorCode.InvalidProject);
  }
  const absRoot = resolve(projectRoot);
  const absTarget = resolve(absRoot, relPath);
  if (!isInsideDir(absRoot, absTarget)) {
    throw oxpError(`${label} escapes project root: ${JSON.stringify(relPath)}`, ErrorCode.InvalidProject);
  }
  return absTarget;
}

async function assertCanonicalContainment(projectRoot: string, targetPath: string, label: string): Promise<void> {
  let canonicalRoot: string;
  let canonicalTarget: string;
  try {
    canonicalRoot = await realpath(projectRoot);
    canonicalTarget = await realpath(targetPath);
  } catch {
    return;
  }
  if (!isInsideDir(canonicalRoot, canonicalTarget)) {
    throw oxpError(`${label} resolves outside project root: ${JSON.stringify(targetPath)}`, ErrorCode.InvalidProject);
  }
}

/** Global `.oxp` directories in priority order (env override first, then OS standard dirs). */
export function resolveGlobalPluginDirs(): string[] {
  const dirs: string[] = [];
  const envDirs = process.env.OXITONE_PLUGINS_DIR;
  if (envDirs) {
    for (const part of envDirs.split(delimiter)) {
      if (part.trim().length > 0) dirs.push(resolve(part.trim()));
    }
  }
  const home = homedir();
  if (process.platform === "darwin") {
    dirs.push(join(home, "Library", "Audio", "Plug-Ins", "Oxitone"));
    dirs.push("/Library/Audio/Plug-Ins/Oxitone");
  } else if (process.platform === "win32") {
    if (process.env.LOCALAPPDATA?.trim()) {
      dirs.push(join(process.env.LOCALAPPDATA.trim(), "Oxitone", "Plugins"));
    }
    if (process.env.CommonProgramFiles?.trim()) {
      dirs.push(join(process.env.CommonProgramFiles.trim(), "Oxitone", "Plugins"));
    }
  } else {
    const xdg = process.env.XDG_DATA_HOME?.trim();
    dirs.push(xdg ? join(xdg, "oxitone", "plugins") : join(home, ".local", "share", "oxitone", "plugins"));
    dirs.push("/usr/local/share/oxitone/plugins");
  }
  return [...new Set(dirs)];
}

/** Project-local `.oxp` directories in priority order (`plugins.directories` + `<root>/plugins`). */
export function resolveProjectPluginDirs(projectRoot: string, config?: SourceProjectConfig): string[] {
  const configured = (config?.plugins?.directories ?? []).map((dir) =>
    resolveContainedProjectPath(projectRoot, dir, "plugins.directories entry"),
  );
  const defaultDir = resolve(projectRoot, "plugins");
  return [...new Set([...configured, defaultDir])];
}

/** Fast O(1) scan of one directory for `*.oxp` files and `*.oxp/` bundles (no `dlopen`). */
export async function discoverOxpPluginsInDir(dir: string, origin: OxpOrigin): Promise<DiscoveredOxp[]> {
  let names: string[];
  try {
    names = (await readdir(dir)).sort(compareUtf8);
  } catch {
    return [];
  }
  const found: DiscoveredOxp[] = [];
  for (const name of names) {
    if (!name.endsWith(".oxp")) continue;
    const full = join(dir, name);
    try {
      const { format, manifest } = await readOxpManifestFast(full);
      found.push({ path: full, format, origin, manifest });
    } catch {
      // Skip malformed/unreadable entries during passive discovery; explicit resolution surfaces errors.
    }
  }
  return found;
}

/** Discover all project-local and global `.oxp` plugins; project-local shadows global by `(pluginId, version)`. */
export async function discoverAllOxpPlugins(
  projectRoot: string,
  config?: SourceProjectConfig,
): Promise<DiscoveredOxp[]> {
  const projectDirs = resolveProjectPluginDirs(projectRoot, config);
  for (const dir of projectDirs) {
    await assertCanonicalContainment(projectRoot, dir, "plugins.directories entry");
  }
  const resolveGlobal = config?.plugins?.resolveGlobal ?? true;
  const globalDirs = resolveGlobal ? resolveGlobalPluginDirs() : [];

  const result: DiscoveredOxp[] = [];
  const seen = new Set<string>();
  const addFrom = async (dirs: string[], origin: OxpOrigin) => {
    for (const dir of dirs) {
      for (const item of await discoverOxpPluginsInDir(dir, origin)) {
        const key = `${item.manifest.plugin.pluginId}@${item.manifest.plugin.pluginVersion}`;
        if (seen.has(key)) continue;
        seen.add(key);
        result.push(item);
      }
    }
  };
  await addFrom(projectDirs, "project");
  await addFrom(globalDirs, "global");
  return result;
}

/** Resolve one declared dependency from `oxitone.json` `plugins.dependencies`. */
export async function resolveOxpDependency(
  pluginId: string,
  dep: ProjectPluginDependency,
  projectRoot: string,
  config?: SourceProjectConfig,
): Promise<ResolvedOxpDependency> {
  validateVersionRange(dep.version);
  const scope = dep.scope ?? "auto";
  const resolveGlobal = config?.plugins?.resolveGlobal ?? true;

  let chosenPath: string | undefined;
  let origin: OxpOrigin = "project";

  if (dep.path) {
    if (scope === "global") {
      throw oxpError(
        `global OXP dependency ${JSON.stringify(pluginId)} cannot specify a project-relative path`,
        ErrorCode.InvalidProject,
      );
    }
    chosenPath = resolveContainedProjectPath(projectRoot, dep.path, `plugins.dependencies[${pluginId}].path`);
    await assertCanonicalContainment(projectRoot, chosenPath, `plugins.dependencies[${pluginId}].path`);
    origin = "project";
  } else {
    const searchSets: { origin: OxpOrigin; dirs: string[] }[] = [];
    if (scope === "auto" || scope === "project") {
      const projectDirs = resolveProjectPluginDirs(projectRoot, config);
      for (const dir of projectDirs) {
        await assertCanonicalContainment(projectRoot, dir, "plugins.directories entry");
      }
      searchSets.push({ origin: "project", dirs: projectDirs });
    }
    if ((scope === "auto" || scope === "global") && resolveGlobal) {
      searchSets.push({ origin: "global", dirs: resolveGlobalPluginDirs() });
    }
    for (const set of searchSets) {
      let best: { ver: ParsedSemver; item: DiscoveredOxp } | undefined;
      for (const dir of set.dirs) {
        for (const item of await discoverOxpPluginsInDir(dir, set.origin)) {
          if (item.manifest.plugin.pluginId !== pluginId) continue;
          if (!matchesVersionRange(item.manifest.plugin.pluginVersion, dep.version)) continue;
          const parsed = parseSemver(item.manifest.plugin.pluginVersion);
          if (!parsed) continue;
          if (!best || compareSemver(parsed, best.ver) > 0) {
            best = { ver: parsed, item };
          }
        }
      }
      if (best) {
        chosenPath = best.item.path;
        origin = set.origin;
        break;
      }
    }
  }

  if (!chosenPath) {
    const disabledNote =
      scope === "global" && !resolveGlobal ? " (global resolution disabled by resolveGlobal=false)" : "";
    throw oxpError(
      `unable to resolve OXP plugin ${JSON.stringify(pluginId)} (version=${dep.version ?? "*"}, scope=${scope})${disabledNote}`,
      ErrorCode.AssetUnavailable,
    );
  }

  const inspection = await inspectOxp(chosenPath);
  if (inspection.manifest.plugin.pluginId !== pluginId) {
    throw oxpError(
      `OXP at ${chosenPath} declares pluginId ${JSON.stringify(inspection.manifest.plugin.pluginId)}, expected ${JSON.stringify(pluginId)}`,
    );
  }
  if (!matchesVersionRange(inspection.manifest.plugin.pluginVersion, dep.version)) {
    throw oxpError(
      `OXP ${pluginId}@${inspection.manifest.plugin.pluginVersion} does not satisfy ${JSON.stringify(dep.version)}`,
    );
  }
  if (dep.sha256 && dep.sha256.toLowerCase() !== inspection.oxpSha256.toLowerCase()) {
    throw oxpError(`OXP package SHA-256 mismatch for ${pluginId}`);
  }
  const { target, artifact } = selectOxpTarget(inspection.manifest);
  const expectedBinaryHash = dep.targets?.[target]?.sha256 ?? dep.targets?.[currentTargetId()]?.sha256;
  if (expectedBinaryHash && expectedBinaryHash.toLowerCase() !== artifact.sha256.toLowerCase()) {
    throw oxpError(`OXP binary SHA-256 mismatch for ${pluginId} (${target})`);
  }

  return {
    pluginId,
    pluginVersion: inspection.manifest.plugin.pluginVersion,
    path: inspection.path,
    format: inspection.format,
    origin,
    oxpSha256: inspection.oxpSha256,
    manifest: inspection.manifest,
    registerOptions: {
      path: inspection.path,
      ...(dep.sha256 ? { expectedOxpHash: dep.sha256 } : {}),
      ...(expectedBinaryHash ? { expectedBinaryHash } : {}),
    },
  };
}

/** Resolve all `plugins.dependencies` declared in `oxitone.json`. */
export async function resolveProjectOxpDependencies(
  projectRoot: string,
  config?: SourceProjectConfig,
): Promise<ResolvedOxpDependency[]> {
  const deps = config?.plugins?.dependencies;
  if (!deps) return [];
  const entries = Object.entries(deps).sort(([a], [b]) => compareUtf8(a, b));
  const resolved: ResolvedOxpDependency[] = [];
  for (const [pluginId, spec] of entries) {
    resolved.push(await resolveOxpDependency(pluginId, spec, projectRoot, config));
  }
  return resolved;
}
