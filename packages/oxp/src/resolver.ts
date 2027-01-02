import {
  ErrorCode,
  OxitoneError,
  type OxpManifest,
  type OxpPackageFormat,
  type ProjectPluginDependency,
  type RegisterOxpOptions,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import {
  OXP_HOST_VERSION,
  assertCanonicalContainment,
  checkOxpHost,
  resolveContainedProjectPath,
  scanOxpPlugins,
  type DiscoveredOxp,
  type OxpOrigin,
} from "./discovery.js";
import { declaredDependencies, isPinned, type PluginReference } from "./dependencies.js";
import { compareUtf8, currentTargetId, oxpError } from "./format.js";
import { loadProjectOxpManifest } from "./project-manifest.js";
import { inspectOxp, openOxp } from "./package.js";
import { compareSemver, matchesVersionRange, parseSemver, validateVersionRange } from "./semver.js";

export { matchesVersionRange } from "./semver.js";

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

function binaryLock(dep: ProjectPluginDependency, target: keyof OxpManifest["targets"]) {
  return dep.targets?.[target]?.sha256 ?? dep.targets?.[currentTargetId()]?.sha256;
}

/** One inventory per resolution, independent of the number of declared dependencies. */
async function resolveFromInventory(
  pluginId: string,
  dep: ProjectPluginDependency,
  projectRoot: string,
  config: SourceProjectConfig | undefined,
  hostVersion: string,
  inventory: () => Promise<DiscoveredOxp[]>,
): Promise<ResolvedOxpDependency> {
  validateVersionRange(dep.version);
  const scope = dep.scope ?? "auto";
  const resolveGlobal = config?.plugins?.resolveGlobal ?? true;
  let chosenPath: string | undefined;
  let origin: OxpOrigin = "project";
  let rejected: OxitoneError | undefined;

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
    const candidates = (await inventory())
      .filter(
        (item) =>
          (scope === "auto" || item.origin === scope) &&
          item.manifest.plugin.pluginId === pluginId &&
          matchesVersionRange(item.manifest.plugin.pluginVersion, dep.version),
      )
      .sort((a, b) =>
        a.origin === b.origin
          ? compareSemver(parseSemver(b.manifest.plugin.pluginVersion)!, parseSemver(a.manifest.plugin.pluginVersion)!)
          : a.origin === "project"
            ? -1
            : 1,
      );
    for (const item of candidates) {
      try {
        const { target, artifact } = checkOxpHost(item.manifest, hostVersion);
        const lock = binaryLock(dep, target);
        if (lock && lock.toLowerCase() !== artifact.sha256)
          throw oxpError(`OXP binary SHA-256 mismatch for ${pluginId} (${target})`);
        // The footer only shortlists candidates. The selected file is fully verified below.
        if (dep.sha256 && (await openOxp(item.path)).oxpSha256 !== dep.sha256.toLowerCase())
          throw oxpError(`OXP package SHA-256 mismatch for ${pluginId}`);
        chosenPath = item.path;
        origin = item.origin;
        break;
      } catch (error) {
        if (!OxitoneError.isOxitoneError(error)) throw error;
        rejected ??= error;
      }
    }
  }
  if (!chosenPath && rejected) throw rejected;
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
  const { target, artifact } = checkOxpHost(inspection.manifest, hostVersion);
  const expectedBinaryHash = binaryLock(dep, target);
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
      expectedOxpHash: inspection.oxpSha256,
      expectedBinaryHash: artifact.sha256,
    },
  };
}

export async function resolveOxpDependency(
  pluginId: string,
  dep: ProjectPluginDependency,
  projectRoot: string,
  config?: SourceProjectConfig,
  hostVersion = OXP_HOST_VERSION,
): Promise<ResolvedOxpDependency> {
  return resolveFromInventory(
    pluginId,
    dep,
    projectRoot,
    config,
    hostVersion,
    async () => (await scanOxpPlugins(projectRoot, config, dep.scope)).plugins,
  );
}

/**
 * Resolve all `plugins.dependencies` declared in `oxitone.json`.
 *
 * A pinned entry selects one build. An open range selects every matching version in
 * `references` that no pin covers, or the highest match when the project uses none.
 */
export async function resolveProjectOxpDependencies(
  projectRoot: string,
  config?: SourceProjectConfig,
  hostVersion = OXP_HOST_VERSION,
  references: readonly PluginReference[] = [],
): Promise<ResolvedOxpDependency[]> {
  config ??= await loadProjectOxpManifest(projectRoot);
  const ids = Object.keys(config?.plugins?.dependencies ?? {}).sort(compareUtf8);
  let items: DiscoveredOxp[] | undefined;
  const scopes = new Set(
    ids
      .flatMap((id) => declaredDependencies(config, id))
      .filter((dep) => !dep.path)
      .map((dep) => dep.scope ?? "auto"),
  );
  const scope = scopes.size === 1 ? [...scopes][0] : "auto";
  const inventory = async () => (items ??= (await scanOxpPlugins(projectRoot, config, scope)).plugins);
  const resolved: ResolvedOxpDependency[] = [];
  for (const pluginId of ids) {
    const versions = new Map<string, ResolvedOxpDependency>();
    const add = async (dep: ProjectPluginDependency) => {
      const next = await resolveFromInventory(pluginId, dep, projectRoot, config, hostVersion, inventory);
      const previous = versions.get(next.pluginVersion);
      if (previous && previous.oxpSha256 !== next.oxpSha256)
        throw oxpError(`plugins.dependencies declares two different builds of ${pluginId}@${next.pluginVersion}`);
      if (!previous) versions.set(next.pluginVersion, next);
    };
    const declared = declaredDependencies(config, pluginId);
    for (const dep of declared.filter(isPinned)) await add(dep);
    for (const dep of declared) {
      if (isPinned(dep)) continue;
      const used = references.filter(
        (r) => r.pluginId === pluginId && matchesVersionRange(r.pluginVersion, dep.version),
      );
      // An instance references an exact version even when its dependency accepts a range.
      for (const { pluginVersion } of used)
        if (!versions.has(pluginVersion)) await add({ ...dep, version: pluginVersion });
      if (!used.length) await add(dep);
    }
    resolved.push(...versions.values());
  }
  return resolved;
}
