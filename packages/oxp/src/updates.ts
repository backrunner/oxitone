import { isDeepStrictEqual } from "node:util";
import { link, lstat, mkdtemp, rm } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import {
  ErrorCode,
  OxitoneError,
  pluginHostRange,
  pluginIdSchema,
  type SourceProjectConfig,
  type OxpRegistry,
  type OxpRelease,
} from "@oxitone/protocol";
import {
  OXP_HOST_VERSION,
  assertCanonicalContainment,
  checkOxpHost,
  scanOxpPlugins,
  type DiscoveredOxp,
  type OxpDiscoveryIssue,
  type OxpOrigin,
  type OxpInventory,
} from "./discovery.js";
import { dependencyFor } from "./dependencies.js";
import { currentTargetId, oxpError } from "./format.js";
import { inspectOxp, openOxp, type OxpInspection } from "./package.js";
import { loadProjectOxpManifest } from "./project-manifest.js";
import {
  automaticOxpAllowed,
  revokedOxp,
  compareInstalledOxp,
  registryOnlyOxp,
  matchesPublishedDigest,
  releaseFromPackage,
  type OxpUpdate,
} from "./registry.js";
import { downloadRelease, readOxpRegistry, type OxpRegistrySource } from "./registry-source.js";

export interface OxpManagementOptions {
  mode: "scan" | "check" | "apply";
  projectRoot?: string;
  source?: OxpRegistrySource;
  pluginId?: string;
  /** Limit comparisons and installs to user-selected IDs for this source. */
  includesPlugin?: (id: string) => boolean;
  /** Present only in background maintenance. A manual update is an explicit decision. */
  automatic?: { allowedVerified: readonly string[] };
}

export interface OxpPluginReport {
  pluginId: string;
  pluginVersion: string;
  origin: OxpOrigin;
  path: string;
  format: DiscoveredOxp["format"];
  hostRange: string;
  compatible: boolean;
  diagnostic?: string;
  update?: OxpUpdate;
  installedPath?: string;
}

export interface OxpManagementReport {
  hostVersion: string;
  target: string;
  plugins: OxpPluginReport[];
  issues: OxpDiscoveryIssue[];
  registry?: OxpRegistry;
  registryOnly?: { pluginId: string; pluginVersion: string }[];
  registryError?: string;
}

function problem(item: DiscoveredOxp, error: unknown): OxpDiscoveryIssue {
  return {
    path: item.path,
    origin: item.origin,
    code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.PluginInstallFailed,
    message: error instanceof Error ? error.message : String(error),
  };
}

export async function fetchOxpRelease(source: OxpRegistrySource, release: OxpRelease, file: string) {
  await downloadRelease(source, release.file, file);
  const pkg = await openOxp(file);
  if (pkg.format !== "solid" || pkg.oxpSha256 !== release.oxpSha256) throw oxpError("OXP registry SHA-256 mismatch");
  if (pkg.entries.reduce((n, e) => n + e.uncompressedSize, 0) > 1024 ** 3)
    throw oxpError("Expanded OXP exceeds the update budget", ErrorCode.BudgetExceeded);
  const verified = await inspectOxp(file);
  checkOxpHost(verified.manifest);
  if (!isDeepStrictEqual(releaseFromPackage(verified, release.file), release))
    throw oxpError("Downloaded OXP metadata or target digests differ from the registry");
  return verified;
}

async function installRelease(
  source: OxpRegistrySource,
  item: DiscoveredOxp,
  before: OxpInspection,
  release: OxpRelease,
  projectRoot?: string,
): Promise<string> {
  const directory = dirname(item.path);
  if (projectRoot) await assertCanonicalContainment(projectRoot, directory, "OXP update directory");
  if (!(await lstat(directory)).isDirectory()) throw oxpError("Refusing a linked update directory");
  if (!isDeepStrictEqual(before.manifest, item.manifest))
    throw oxpError("Installed OXP changed during scan", ErrorCode.SourceChanged);
  const stage = await mkdtemp(join(directory, ".oxp-update-"));
  try {
    const file = join(stage, "download");
    await fetchOxpRelease(source, release, file);
    if (projectRoot) await assertCanonicalContainment(projectRoot, directory, "OXP update directory");
    if ((await openOxp(item.path)).oxpSha256 !== before.oxpSha256)
      throw oxpError("Installed OXP changed during update", ErrorCode.SourceChanged);
    // One filesystem, one atomic no-clobber publish. Old projects keep their original files.
    const destination = join(directory, `${release.pluginId}@${release.pluginVersion}.oxp`);
    try {
      await link(file, destination);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
      const matching =
        (await lstat(destination)).isFile() &&
        (await inspectOxp(destination).catch(() => undefined))?.oxpSha256 === release.oxpSha256;
      if (!matching)
        throw oxpError("OXP update destination already exists with different contents", ErrorCode.PluginTaskConflict);
    }
    return destination;
  } finally {
    await rm(stage, { recursive: true, force: true });
  }
}

/** Scanning never executes a plugin. Applying is explicit and confined to one installation scope. */
export async function manageOxpUpdates(options: OxpManagementOptions): Promise<OxpManagementReport> {
  const run = await createOxpUpdateSession(options);
  return run(options);
}

/** Take a single inventory for a batch of disjoint registry routes. Start a new session after the batch. */
export async function createOxpUpdateSession({
  mode,
  projectRoot,
}: Pick<OxpManagementOptions, "mode" | "projectRoot">) {
  const root = projectRoot ? resolve(projectRoot) : undefined;
  const config = root ? await loadProjectOxpManifest(root) : undefined;
  const scope = mode === "scan" ? "auto" : root ? "project" : "global";
  const inventory = await scanOxpPlugins(root, config, scope);
  return (route: Omit<OxpManagementOptions, "mode" | "projectRoot">) =>
    manageInventory({ ...route, mode }, root, config, inventory);
}

async function manageInventory(
  options: OxpManagementOptions,
  root: string | undefined,
  config: SourceProjectConfig | undefined,
  inventory: OxpInventory,
): Promise<OxpManagementReport> {
  if (options.mode !== "scan" && !options.source)
    throw oxpError("Configure an OXP registry first", ErrorCode.InvalidProject);
  if (options.pluginId !== undefined && !pluginIdSchema.safeParse(options.pluginId).success)
    throw oxpError("Invalid OXP plugin ID", ErrorCode.InvalidProject);
  const { plugins } = inventory;
  const issues = [...inventory.issues];
  const report: OxpManagementReport = {
    hostVersion: OXP_HOST_VERSION,
    target: currentTargetId(),
    plugins: [],
    issues,
  };
  let registry: OxpRegistry | undefined;
  if (options.source) {
    try {
      registry = await readOxpRegistry(options.source);
      report.registry = registry;
      if (options.mode === "scan")
        report.registryOnly = registryOnlyOxp(plugins, registry).filter(
          ({ pluginId }) => options.includesPlugin?.(pluginId) ?? true,
        );
    } catch (error) {
      if (options.mode !== "scan") throw error;
      report.registryError = error instanceof Error ? error.message : String(error);
    }
  }
  const attempted = new Set<string>();
  for (const item of plugins) {
    const pm = item.manifest.plugin;
    if ((options.pluginId && options.pluginId !== pm.pluginId) || options.includesPlugin?.(pm.pluginId) === false)
      continue;
    const row: OxpPluginReport = {
      pluginId: pm.pluginId,
      pluginVersion: pm.pluginVersion,
      origin: item.origin,
      path: item.path,
      format: item.format,
      hostRange: pluginHostRange(pm),
      compatible: true,
    };
    report.plugins.push(row);
    try {
      checkOxpHost(item.manifest);
    } catch (error) {
      row.compatible = false;
      row.diagnostic = problem(item, error).message;
    }
    if (!registry || !options.source) continue;
    try {
      const update = (row.update = compareInstalledOxp(
        item,
        plugins,
        registry,
        dependencyFor(config, pm, item.origin),
      ));
      const local = await inspectOxp(item.path);
      if (revokedOxp(registry, pm.pluginId, pm.pluginVersion, local.oxpSha256)) {
        update.status = "revoked";
        row.diagnostic = "Withdrawn by the registry. Review before loading. Local files were preserved.";
        continue;
      }
      if (update.status === "unverified" || update.status === "unlisted") continue;
      if (!matchesPublishedDigest(local, registry)) {
        update.status = "digest-mismatch";
        throw oxpError("Installed OXP differs from the registry for this version");
      }
      const release = update.release;
      if (!release || update.status !== "available") continue;
      if (options.automatic && !automaticOxpAllowed(registry, pm.pluginId, options.automatic.allowedVerified)) {
        update.status = "manual";
        continue;
      }
      if (options.mode !== "apply" || attempted.has(release.oxpSha256)) continue;
      attempted.add(release.oxpSha256);
      row.installedPath = await installRelease(options.source, item, local, release, root);
      update.status = "installed";
      update.installedVersion = release.pluginVersion;
    } catch (error) {
      const issue = problem(item, error);
      row.diagnostic = issue.message;
      issues.push(issue);
    }
  }
  if (options.pluginId && !report.plugins.length)
    throw oxpError(`OXP plugin ${options.pluginId} is not installed in this scope`, ErrorCode.AssetUnavailable);
  return report;
}
