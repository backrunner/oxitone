import { readdir, realpath, lstat } from "node:fs/promises";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, isAbsolute, join, relative, resolve } from "node:path";
import {
  ErrorCode,
  OxitoneError,
  pluginHostRange,
  supportsPluginHost,
  type OxpManifest,
  type OxpPackageFormat,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import { compareUtf8, oxpError, selectOxpTarget } from "./format.js";
import { loadProjectOxpManifest } from "./project-manifest.js";
import { readSolidManifestFast } from "./solid.js";
import { readBundleManifestFast } from "./bundle.js";

export type OxpOrigin = "project" | "global";

export interface DiscoveredOxp {
  path: string;
  format: OxpPackageFormat;
  origin: OxpOrigin;
  manifest: OxpManifest;
}

export interface OxpDiscoveryIssue {
  path: string;
  origin: OxpOrigin;
  code: string;
  message: string;
}

export interface OxpInventory {
  plugins: DiscoveredOxp[];
  issues: OxpDiscoveryIssue[];
}

export const OXP_HOST_VERSION: string = JSON.parse(
  readFileSync(new URL("../package.json", import.meta.url), "utf8"),
).version;

export function checkOxpHost(manifest: OxpManifest, hostVersion = OXP_HOST_VERSION, target?: string) {
  const pm = manifest.plugin;
  if (!supportsPluginHost(pm, hostVersion)) {
    throw oxpError(
      `${pm.pluginId}@${pm.pluginVersion} requires Oxitone ${pluginHostRange(pm)} (current ${hostVersion})`,
      ErrorCode.PluginAbiMismatch,
    );
  }
  return selectOxpTarget(manifest, target);
}

function isInsideDir(root: string, target: string): boolean {
  const rel = relative(root, target);
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
}

export function resolveContainedProjectPath(projectRoot: string, relPath: string, label: string): string {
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

export async function assertCanonicalContainment(
  projectRoot: string,
  targetPath: string,
  label: string,
): Promise<void> {
  let canonicalRoot: string;
  let canonicalTarget: string;
  try {
    canonicalRoot = await realpath(projectRoot);
    canonicalTarget = await realpath(targetPath);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return;
    throw error;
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

/** Automatic publication never falls through to a system directory or a relative environment override. */
export function userPluginDirectory() {
  const override = process.env.OXITONE_PLUGINS_DIR?.split(delimiter)
    .map((p) => p.trim())
    .find(Boolean);
  if (override) return isAbsolute(override) ? resolve(override) : undefined;
  if (process.platform === "win32" && !process.env.LOCALAPPDATA?.trim()) return;
  const first = resolveGlobalPluginDirs()[0];
  return first && isAbsolute(first) ? first : undefined;
}

/** Project-local `.oxp` directories in priority order (`plugins.directories` + `<root>/plugins`). */
export function resolveProjectPluginDirs(projectRoot: string, config?: SourceProjectConfig): string[] {
  const configured = (config?.plugins?.directories ?? []).map((dir) =>
    resolveContainedProjectPath(projectRoot, dir, "plugins.directories entry"),
  );
  const defaultDir = resolve(projectRoot, "plugins");
  return [...new Set([...configured, defaultDir])];
}

export async function discoverOxpPluginsInDir(
  dir: string,
  origin: OxpOrigin,
  issues?: OxpDiscoveryIssue[],
): Promise<DiscoveredOxp[]> {
  const report = (path: string, error: unknown) =>
    issues?.push({
      path,
      origin,
      code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.AssetUnavailable,
      message: error instanceof Error ? error.message : String(error),
    });
  let names: string[];
  try {
    names = (await readdir(dir)).filter((name) => name.endsWith(".oxp")).sort(compareUtf8);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "ENOENT") report(dir, error);
    return [];
  }
  async function read(path: string): Promise<DiscoveredOxp> {
    const info = await lstat(path);
    if (info.isFile()) return { path, origin, format: "solid", manifest: await readSolidManifestFast(path) };
    if (info.isDirectory()) return { path, origin, format: "bundle", manifest: await readBundleManifestFast(path) };
    throw oxpError("OXP discovery skips symlinks and special files");
  }
  const found: DiscoveredOxp[] = [];
  // Bound open handles and manifest buffers. Settle each batch in filename order, including errors.
  const batchSize = 4;
  for (let i = 0; i < names.length; i += batchSize) {
    const paths = names.slice(i, i + batchSize).map((name) => join(dir, name));
    const batch = await Promise.allSettled(paths.map(read));
    for (const [index, item] of batch.entries()) {
      if (item.status === "fulfilled") found.push(item.value);
      else report(paths[index]!, item.reason);
    }
  }
  return found;
}

/** Read the full inventory including shadowed copies and diagnostics. Omitting the root scans globals only. */
export async function scanOxpPlugins(
  projectRoot?: string,
  config?: SourceProjectConfig,
  scope: OxpOrigin | "auto" = "auto",
): Promise<OxpInventory> {
  if (projectRoot && !config) config = await loadProjectOxpManifest(projectRoot);
  const plugins: DiscoveredOxp[] = [];
  const issues: OxpDiscoveryIssue[] = [];
  if (projectRoot && scope !== "global") {
    for (const dir of resolveProjectPluginDirs(projectRoot, config)) {
      await assertCanonicalContainment(projectRoot, dir, "plugins.directories entry");
      plugins.push(...(await discoverOxpPluginsInDir(dir, "project", issues)));
    }
  }
  if (scope !== "project" && config?.plugins?.resolveGlobal !== false) {
    for (const dir of resolveGlobalPluginDirs()) {
      plugins.push(...(await discoverOxpPluginsInDir(dir, "global", issues)));
    }
  }
  return { plugins, issues };
}

/** Prefer the first compatible copy in project/global order for each ID and version. */
export async function discoverAllOxpPlugins(
  projectRoot: string,
  config?: SourceProjectConfig,
): Promise<DiscoveredOxp[]> {
  const { plugins } = await scanOxpPlugins(projectRoot, config);
  return selectDiscoveredOxp(plugins);
}

export function selectDiscoveredOxp(plugins: readonly DiscoveredOxp[]): DiscoveredOxp[] {
  const selected = new Map<string, DiscoveredOxp>();
  const supported = new Set<string>();
  for (const item of plugins) {
    const pm = item.manifest.plugin;
    const key = `${pm.pluginId}@${pm.pluginVersion}`;
    if (supported.has(key)) continue;
    try {
      checkOxpHost(item.manifest);
      supported.add(key);
      selected.set(key, item);
    } catch {
      if (!selected.has(key)) selected.set(key, item);
    }
  }
  return [...selected.values()];
}
