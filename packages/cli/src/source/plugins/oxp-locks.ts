import { checkOxpHost, currentTargetId, openOxp, type DiscoveredOxp } from "@oxitone/oxp";
import type { OxpTargetId, ProjectPluginDependency } from "@oxitone/protocol";

/** The plugin binary selected by a lock for one target, when it names one. */
export function lockedBinary(lock: ProjectPluginDependency | undefined, target: OxpTargetId): string | undefined {
  return (lock?.targets?.[target]?.sha256 ?? lock?.targets?.[currentTargetId()]?.sha256)?.toLowerCase();
}

/** Whether an installed package is the build selected by a lock. Throws when it has no build for this host. */
export async function matchesLock(item: DiscoveredOxp, lock: ProjectPluginDependency): Promise<boolean> {
  const { target, artifact } = checkOxpHost(item.manifest);
  const binary = lockedBinary(lock, target);
  if (binary && binary !== artifact.sha256) return false;
  return !lock.sha256 || (await openOxp(item.path)).oxpSha256 === lock.sha256.toLowerCase();
}

/** A lock that selects another installed version leaves this version free to be used next to it. */
export async function locksAnotherVersion(
  item: DiscoveredOxp,
  lock: ProjectPluginDependency,
  inventory: readonly DiscoveredOxp[],
): Promise<boolean> {
  const { pluginId, pluginVersion } = item.manifest.plugin;
  for (const other of inventory) {
    const plugin = other.manifest.plugin;
    if (plugin.pluginId !== pluginId || plugin.pluginVersion === pluginVersion) continue;
    if (await matchesLock(other, lock).catch(() => false)) return true;
  }
  return false;
}
