import type { ProjectPluginDeclaration, ProjectPluginDependency, SourceProjectConfig } from "@oxitone/protocol";
import type { OxpOrigin } from "./discovery.js";
import { matchesVersionRange } from "./semver.js";

/** The exact plugin version named by an instrument or effect in a project. */
export interface PluginReference {
  pluginId: string;
  pluginVersion: string;
}

interface AuthoredPlugins {
  channels: readonly { instrument: PluginReference; effectChain?: readonly PluginReference[] | undefined }[];
  mixerChannels: readonly { inserts?: readonly PluginReference[] | undefined }[];
}

/** Every plugin version used by a snapshot, in authoring order and without duplicates. */
export function pluginReferences(snapshot: AuthoredPlugins): PluginReference[] {
  const used = new Map<string, PluginReference>();
  const add = ({ pluginId, pluginVersion }: PluginReference) =>
    used.set(`${pluginId}@${pluginVersion}`, { pluginId, pluginVersion });
  for (const channel of snapshot.channels) {
    add(channel.instrument);
    channel.effectChain?.forEach(add);
  }
  for (const bus of snapshot.mixerChannels) bus.inserts?.forEach(add);
  return [...used.values()];
}

/** All versions declared for one plugin ID. */
export function declaredDependencies(
  config: SourceProjectConfig | undefined,
  pluginId: string,
): readonly ProjectPluginDependency[] {
  const dependencies = config?.plugins?.dependencies;
  const declared = dependencies && Object.hasOwn(dependencies, pluginId) ? dependencies[pluginId] : undefined;
  return declared === undefined ? [] : Array.isArray(declared) ? declared : [declared];
}

/** A package path or digest selects one build. Other entries follow the versions used by the project. */
export function isPinned(dep: ProjectPluginDependency): boolean {
  return Boolean(dep.path || dep.sha256 || Object.keys(dep.targets ?? {}).length);
}

/** A lock is written as `^version`, naming the version it was created for. */
function namesVersion(dep: ProjectPluginDependency, version: string): boolean {
  return dep.version.trim().replace(/^[\^~=]\s*/, "") === version;
}

/** The declaration that governs an installed version, preferring the one created for it. */
export function dependencyFor(
  config: SourceProjectConfig | undefined,
  plugin: PluginReference,
  origin?: OxpOrigin,
): ProjectPluginDependency | undefined {
  const declared = declaredDependencies(config, plugin.pluginId);
  const inScope = (dep: ProjectPluginDependency) =>
    !origin || !dep.scope || dep.scope === "auto" || dep.scope === origin;
  const matches = declared.filter((dep) => matchesVersionRange(plugin.pluginVersion, dep.version));
  return (
    matches.find((dep) => inScope(dep) && namesVersion(dep, plugin.pluginVersion)) ??
    matches.find(inScope) ??
    matches[0] ??
    declared[0]
  );
}

/**
 * Lock one more version without disturbing the others. The same version is replaced.
 * `usage` lists the versions in use before and after an edit: a lock whose last use was
 * just removed is dropped, and a range that only served the new version becomes its lock.
 */
export function withDependency(
  config: SourceProjectConfig,
  plugin: PluginReference,
  next: ProjectPluginDependency,
  usage?: { before: readonly PluginReference[]; after: readonly PluginReference[] },
): SourceProjectConfig {
  const versions = (references: readonly PluginReference[] = []) =>
    references.filter((r) => r.pluginId === plugin.pluginId).map((r) => r.pluginVersion);
  const after = versions(usage?.after);
  const removed = versions(usage?.before).filter((version) => !after.includes(version));
  const kept = declaredDependencies(config, plugin.pluginId).filter((dep) => {
    if (isPinned(dep)) {
      if (dep.sha256 && dep.sha256.toLowerCase() === next.sha256?.toLowerCase()) return false;
      return !namesVersion(dep, plugin.pluginVersion) && !removed.some((version) => namesVersion(dep, version));
    }
    if (!usage || !matchesVersionRange(plugin.pluginVersion, dep.version)) return true;
    return after.some((version) => version !== plugin.pluginVersion && matchesVersionRange(version, dep.version));
  });
  const declaration: ProjectPluginDeclaration = kept.length ? [...kept, next] : next;
  return {
    ...config,
    plugins: {
      ...config.plugins,
      dependencies: { ...config.plugins?.dependencies, [plugin.pluginId]: declaration },
    },
  };
}
