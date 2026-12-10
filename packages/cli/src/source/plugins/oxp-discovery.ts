import { discoverAllOxpPlugins, matchesVersionRange, openOxp, selectOxpTarget } from "@oxitone/oxp";
import type { EngineOptions, PluginCatalogEntry, RegisterOxpOptions } from "@oxitone/protocol";
import type { SourceRead } from "../files/read-set.js";
import { sourceHash } from "../syntax/program.js";
import { canonicalPath, readManifestConfig } from "./oxp-manifest.js";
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
  const discovered = await discoverAllOxpPlugins(projectRoot, config);
  const plugins: DiscoveredPlugin[] = [];
  for (const item of discovered) {
    const pm = item.manifest.plugin;
    const oxpPath = await canonicalPath(item.path);
    let supported = true;
    let diagnostic: string | undefined;
    let selectedTarget: ReturnType<typeof selectOxpTarget> | undefined;
    try {
      selectedTarget = selectOxpTarget(item.manifest);
    } catch (error) {
      supported = false;
      diagnostic = error instanceof Error ? error.message : String(error);
    }
    const kind: PluginCatalogEntry["kind"] = pm.audioPassthrough ? "visualizer" : pm.kind;
    const rawLocked = config?.plugins?.dependencies?.[pm.pluginId];
    const depScope = rawLocked?.scope ?? "auto";
    const scopeMatches =
      depScope === "auto" ||
      (depScope === "project" && item.origin === "project") ||
      (depScope === "global" && item.origin === "global");
    const lockedDep =
      rawLocked && scopeMatches && matchesVersionRange(pm.pluginVersion, rawLocked.version) ? rawLocked : undefined;
    const expectedBinaryHash = selectedTarget ? lockedDep?.targets?.[selectedTarget.target]?.sha256 : undefined;
    const entry: PluginCatalogEntry = {
      handle: sourceHash(`oxp:${item.origin}:${oxpPath}:${pm.pluginId}:${pm.pluginVersion}`),
      pluginId: pm.pluginId,
      pluginVersion: pm.pluginVersion,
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
      selectOxpTarget(pkg.manifest, registration.target);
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
