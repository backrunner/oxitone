import { basename } from "node:path";
import {
  checkOxpHost,
  automaticOxpAllowed,
  compareInstalledOxp,
  dependencyFor,
  matchesVersionRange,
  openOxp,
  scanOxpPlugins,
  selectDiscoveredOxp,
} from "@oxitone/oxp";
import {
  pluginHostRange,
  type EngineOptions,
  type PluginCatalogEntry,
  type RegisterOxpOptions,
} from "@oxitone/protocol";
import { includesPlugin, profiles } from "../../oxp/sources.js";
import { catalogRegistry, readSettings } from "../../oxp/settings.js";
import type { SourceRead } from "../files/read-set.js";
import { sourceHash } from "../syntax/program.js";
import { canonicalPath, readManifestConfig } from "./oxp-manifest.js";
import { lockedBinary, locksAnotherVersion, matchesLock } from "./oxp-locks.js";
import type { DiscoveredPlugin } from "./plugin-discovery.js";

export {
  canonicalPathSync,
  extractOxpDeclarativeUis,
  mergeOxpPlugins,
  mergePluginUis,
  oxpReadEvidencePaths,
  readManifestConfig,
  resolveManifestOxpPlugins,
  type ManifestOxpResolution,
} from "./oxp-manifest.js";

/** Discover project-local and global `.oxp` plugins via fast O(1) manifest reads (no `dlopen`). */
export async function discoverOxpCatalogPlugins(
  projectRoot: string,
  files?: ReadonlyMap<string, string>,
): Promise<{
  plugins: DiscoveredPlugin[];
  reads: SourceRead[];
  policy?: NonNullable<EngineOptions["allowPlugins"]>;
  loadBuiltins?: boolean;
}> {
  const { config, reads } = await readManifestConfig(projectRoot, files);
  const inventory = await scanOxpPlugins(projectRoot, config);
  const discovered = selectDiscoveredOxp(inventory.plugins);
  const sources = profiles(await readSettings().catch(() => undefined));
  const caches = await Promise.all(sources.map((s) => catalogRegistry(s)));
  const plugins: DiscoveredPlugin[] = [];
  for (const item of discovered) {
    const pm = item.manifest.plugin;
    const oxpPath = await canonicalPath(item.path);
    let supported = true;
    let diagnostic: string | undefined;
    let selectedTarget: ReturnType<typeof checkOxpHost> | undefined;
    try {
      selectedTarget = checkOxpHost(item.manifest);
    } catch (error) {
      supported = false;
      diagnostic = error instanceof Error ? error.message : String(error);
    }
    const kind: PluginCatalogEntry["kind"] = pm.audioPassthrough ? "visualizer" : pm.kind;
    const declared = dependencyFor(config, pm, item.origin);
    const depScope = declared?.scope ?? "auto";
    const scopeMatches =
      depScope === "auto" ||
      (depScope === "project" && item.origin === "project") ||
      (depScope === "global" && item.origin === "global");
    let lockedDep =
      declared && scopeMatches && matchesVersionRange(pm.pluginVersion, declared.version) ? declared : undefined;
    if (supported && lockedDep) {
      try {
        if (!(await matchesLock(item, lockedDep))) {
          if (!(await locksAnotherVersion(item, lockedDep, inventory.plugins))) {
            supported = false;
            diagnostic = "The project pins a different OXP build";
          }
          lockedDep = undefined;
        }
      } catch (error) {
        supported = false;
        diagnostic = error instanceof Error ? error.message : String(error);
      }
    }
    const expectedBinaryHash = selectedTarget && lockedBinary(lockedDep, selectedTarget.target);
    let registryStatus: PluginCatalogEntry["registryStatus"];
    const cache = caches[sources.findIndex((s) => includesPlugin(s, pm.pluginId))];
    if (cache?.registry) {
      const update = compareInstalledOxp(item, inventory.plugins, cache.registry, declared);
      registryStatus = {
        status:
          update.status === "available" && !automaticOxpAllowed(cache.registry, pm.pluginId, cache.allowedVerified)
            ? "manual"
            : update.status,
        version: update.installedVersion ?? update.release?.pluginVersion ?? update.latest,
        cached: cache.failed === true,
      };
    } else if (cache?.failed) registryStatus = { status: "failed", cached: false };
    const entry: PluginCatalogEntry = {
      handle: sourceHash(`oxp:${item.origin}:${oxpPath}:${pm.pluginId}:${pm.pluginVersion}`),
      pluginId: pm.pluginId,
      pluginVersion: pm.pluginVersion,
      hostRange: pluginHostRange(pm),
      ...(registryStatus ? { registryStatus } : {}),
      displayName: pm.displayName,
      vendor: pm.vendor,
      kind,
      source: item.origin === "project" ? "oxp-project" : "oxp-global",
      availability: supported ? "available" : "unsupported",
      validation: "unverified",
      oxpPath,
      oxpFormat: item.format,
      parameters: pm.parameters,
      usages: [],
      ...(pm.license ? { license: pm.license } : {}),
      ...(lockedDep?.sha256 ? { sha256: lockedDep.sha256 } : {}),
      ...(diagnostic ? { diagnostic } : {}),
    };
    const registration: RegisterOxpOptions | undefined = supported
      ? {
          path: oxpPath,
          ...(lockedDep?.sha256 ? { expectedOxpHash: lockedDep.sha256 } : {}),
          ...(expectedBinaryHash ? { expectedBinaryHash } : {}),
        }
      : undefined;
    plugins.push({
      entry,
      ...(registration ? { oxpRegistration: registration } : {}),
      reads: [],
    });
  }
  for (const issue of inventory.issues) {
    const name = basename(issue.path);
    plugins.push({
      reads: [],
      entry: {
        handle: sourceHash(`invalid-oxp:${issue.origin}:${issue.path}`),
        pluginId: name,
        pluginVersion: "unknown",
        displayName: name,
        vendor: "",
        kind: "unknown",
        source: issue.origin === "project" ? "oxp-project" : "oxp-global",
        oxpPath: issue.path,
        availability: "invalid",
        validation: "unverified",
        parameters: [],
        usages: [],
        diagnostic: issue.message,
      },
    });
  }
  return {
    plugins,
    reads,
    ...(config?.plugins?.policy ? { policy: config.plugins.policy } : {}),
    ...(config?.plugins?.loadBuiltins !== undefined ? { loadBuiltins: config.plugins.loadBuiltins } : {}),
  };
}

/** Create a catalog entry for an explicit frame `oxpPlugins` registration not yet discovered. */
export async function frameOxpCatalogEntry(registration: RegisterOxpOptions): Promise<DiscoveredPlugin | undefined> {
  try {
    const oxpPath = await canonicalPath(registration.path);
    const pkg = await openOxp(oxpPath);
    const pm = pkg.manifest.plugin;
    let supported = true;
    let diagnostic: string | undefined;
    try {
      checkOxpHost(pkg.manifest, undefined, registration.target);
    } catch (error) {
      supported = false;
      diagnostic = error instanceof Error ? error.message : String(error);
    }
    const kind: PluginCatalogEntry["kind"] = pm.audioPassthrough ? "visualizer" : pm.kind;
    return {
      ...(supported ? { oxpRegistration: { ...registration, path: oxpPath } } : {}),
      reads: [],
      entry: {
        handle: sourceHash(`oxp:frame:${JSON.stringify({ ...registration, path: oxpPath })}`),
        pluginId: pm.pluginId,
        pluginVersion: pm.pluginVersion,
        hostRange: pluginHostRange(pm),
        displayName: pm.displayName,
        vendor: pm.vendor,
        source: "oxp-project",
        kind,
        availability: supported ? "available" : "unsupported",
        validation: "unverified",
        oxpPath,
        oxpFormat: pkg.format,
        ...(registration.expectedOxpHash ? { sha256: registration.expectedOxpHash } : {}),
        ...(pm.license ? { license: pm.license } : {}),
        ...(diagnostic ? { diagnostic } : {}),
        parameters: pm.parameters,
        usages: [],
      },
    };
  } catch {
    return undefined;
  }
}
