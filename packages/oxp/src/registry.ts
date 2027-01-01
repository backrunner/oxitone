import { basename, dirname } from "node:path";
import {
  ErrorCode,
  compareSemver,
  matchesVersionRange,
  oxpRegistrySchema,
  parseSemver,
  supportsPluginHost,
  type OxpRegistry,
  type OxpUpdateStatus,
  type OxpRelease,
  type OxpTargetId,
  type ProjectPluginDependency,
} from "@oxitone/protocol";
import { OXP_HOST_VERSION, checkOxpHost, userPluginDirectory, type DiscoveredOxp } from "./discovery.js";
import { compareUtf8, currentHostTargets, oxpError } from "./format.js";
import { oxpPackageName } from "./npm/profile.js";
import { inspectOxp, type OxpInspection } from "./package.js";

export function releaseFromPackage(pkg: OxpInspection, file: string): OxpRelease {
  if (pkg.format !== "solid") throw oxpError("Only solid OXP packages can be distributed through a registry");
  const { pluginId, pluginVersion, vendor, kind, abiMajor, abiMinor, minHostVersion, maxHostVersionExclusive } =
    pkg.manifest.plugin;
  const targets: OxpRelease["targets"] = {};
  for (const target of pkg.targets as OxpTargetId[]) targets[target] = pkg.manifest.targets[target]!.sha256;
  return {
    pluginId,
    pluginVersion,
    vendor,
    kind,
    abiMajor,
    abiMinor,
    minHostVersion,
    ...(maxHostVersionExclusive ? { maxHostVersionExclusive } : {}),
    file,
    oxpSha256: pkg.oxpSha256,
    targets,
  };
}

export function parseOxpRegistry(input: unknown): OxpRegistry {
  if (input && typeof input === "object" && "formatVersion" in input && input.formatVersion !== 1)
    throw oxpError("Unsupported OXP registry formatVersion", ErrorCode.ProtocolVersionUnsupported);
  const result = oxpRegistrySchema.safeParse(input);
  if (!result.success) throw oxpError(`Invalid OXP registry: ${result.error.issues[0]?.message}`);
  return result.data;
}

/** Build a static, relocatable registry from verified sibling artifacts. */
export async function createOxpRegistry(paths: readonly string[]): Promise<OxpRegistry> {
  const releases: OxpRelease[] = [];
  for (const path of [...paths].sort(compareUtf8)) {
    releases.push(releaseFromPackage(await inspectOxp(path), basename(path)));
  }
  return parseOxpRegistry({ formatVersion: 1, releases });
}

export type { OxpUpdateStatus } from "@oxitone/protocol";

export interface OxpUpdate {
  status: OxpUpdateStatus;
  latest?: string;
  installedVersion?: string;
  release?: OxpRelease;
}

function targetRank(release: OxpRelease): number {
  return currentHostTargets().findIndex((target) => release.targets[target] !== undefined);
}

export function revokedOxp(registry: OxpRegistry, id: string, version: string, sha256?: string) {
  const policy = registry.catalog;
  return Boolean(
    policy?.blockedScopes?.includes("@" + id.split(".")[0]) ||
    policy?.publishers.some((p) => p.pluginId === id && p.blocked) ||
    (policy?.revoked ?? registry.access?.revoked)?.some(
      (r) => (r.pluginId === id && r.pluginVersion === version) || r.oxpSha256 === sha256,
    ),
  );
}

/** Local/private feeds use the user's explicit registry trust. Reviewed catalogs also require publisher consent. */
export function automaticOxpAllowed(registry: OxpRegistry, id: string, allowed: readonly string[]) {
  if (!registry.catalog) return true;
  const p = registry.catalog.publishers.find((pub) => pub.pluginId === id);
  return !!p && !p.blocked && p.autoUpdate && (p.tier === "official" || allowed.includes(oxpPackageName(id)));
}

/** Compare one local release without loading code. A project can narrow but never expand automatic upgrades. */
export function compareOxpRegistry(
  item: DiscoveredOxp,
  registry: OxpRegistry,
  dep?: ProjectPluginDependency,
  hostVersion = OXP_HOST_VERSION,
): OxpUpdate {
  const pm = item.manifest.plugin;
  const current = parseSemver(pm.pluginVersion)!;
  if (revokedOxp(registry, pm.pluginId, pm.pluginVersion)) return { status: "revoked" };
  const byId = registry.releases.filter((r) => r.pluginId === pm.pluginId);
  if (!byId.length) return { status: "unlisted" };
  const releases = byId.filter((r) => r.vendor === pm.vendor && r.kind === pm.kind && r.abiMajor === pm.abiMajor);
  if (!releases.length) return { status: "identity-mismatch" };
  if ((registry.catalog || registry.access) && item.format === "solid") {
    const sameVersion = releases.filter((r) => r.pluginVersion === pm.pluginVersion);
    const known =
      sameVersion.find((r) => Object.keys(item.manifest.targets).every((t) => r.targets[t as OxpTargetId])) ??
      sameVersion[0];
    if (!known) return { status: "unverified" };
    if (
      !Object.entries(item.manifest.targets).every(
        ([target, artifact]) => known.targets[target as OxpTargetId] === artifact.sha256,
      )
    )
      return { status: "digest-mismatch" };
  }
  const newer = releases
    .filter((r) => {
      const version = parseSemver(r.pluginVersion)!;
      return !version.prerelease.length && compareSemver(version, current) > 0;
    })
    .sort(
      (a, b) =>
        compareSemver(parseSemver(b.pluginVersion)!, parseSemver(a.pluginVersion)!) || targetRank(a) - targetRank(b),
    );
  if (!newer.length) return { status: "current" };
  const latest = newer[0]!.pluginVersion;
  const compatible = newer.filter((r) => supportsPluginHost(r, hostVersion) && targetRank(r) >= 0);
  if (!compatible.length) return { status: "incompatible", latest };
  const release = compatible.find(
    (r) =>
      matchesVersionRange(r.pluginVersion, `^${pm.pluginVersion}`) &&
      matchesVersionRange(r.pluginVersion, dep?.version),
  );
  if (!release) return { status: "outside-range", latest };
  if (dep?.sha256 || dep?.path || Object.keys(dep?.targets ?? {}).length) return { status: "locked", latest, release };
  if (item.format === "bundle" || current.prerelease.length) return { status: "development", latest, release };
  return { status: "available", latest, release };
}

/** An existing release with the same identity and host target must be immutable. */
export function matchesPublishedDigest(item: OxpInspection, registry: OxpRegistry): boolean {
  const pm = item.manifest.plugin;
  const target = currentHostTargets().find((t) => item.manifest.targets[t]);
  if (!target || item.format === "bundle") return true;
  const record = registry.releases.find(
    (r) => r.pluginId === pm.pluginId && r.pluginVersion === pm.pluginVersion && r.targets[target],
  );
  return record ? record.oxpSha256 === item.oxpSha256 : !registry.catalog && !registry.access;
}

/** Compare in context, so an older retained copy never prompts a downgrade or redundant install. */
export function compareInstalledOxp(
  item: DiscoveredOxp,
  inventory: readonly DiscoveredOxp[],
  registry: OxpRegistry,
  dep?: ProjectPluginDependency,
): OxpUpdate {
  const update = compareOxpRegistry(item, registry, dep);
  const release = update.release;
  if (update.status !== "available" || !release) return update;
  if (dep?.scope && dep.scope !== "auto" && dep.scope !== item.origin) return { ...update, status: "locked" };
  if (item.origin === "global" && dirname(item.path) !== userPluginDirectory()) return { ...update, status: "system" };
  const current = item.manifest.plugin;
  const candidate = parseSemver(release.pluginVersion)!;
  for (const other of inventory) {
    const pm = other.manifest.plugin;
    if (
      other.origin !== item.origin ||
      pm.pluginId !== current.pluginId ||
      pm.vendor !== current.vendor ||
      pm.kind !== current.kind ||
      other.format !== "solid"
    )
      continue;
    if (revokedOxp(registry, pm.pluginId, pm.pluginVersion)) continue;
    const version = parseSemver(pm.pluginVersion)!;
    if (
      version.prerelease.length ||
      compareSemver(version, candidate) < 0 ||
      !matchesVersionRange(pm.pluginVersion, `^${current.pluginVersion}`) ||
      !matchesVersionRange(pm.pluginVersion, dep?.version)
    )
      continue;
    try {
      checkOxpHost(other.manifest);
      return { ...update, status: "installed", installedVersion: pm.pluginVersion };
    } catch {
      // A newer package for another host cannot replace this candidate.
    }
  }
  return update;
}

/** Report a single installable version for each registry-only plugin, without fetching its archive. */
export function registryOnlyOxp(inventory: readonly DiscoveredOxp[], registry: OxpRegistry) {
  const installed = new Set(inventory.map((item) => item.manifest.plugin.pluginId));
  const available = new Map<string, string>();
  for (const release of registry.releases) {
    if (installed.has(release.pluginId) || targetRank(release) < 0 || !supportsPluginHost(release, OXP_HOST_VERSION))
      continue;
    const version = parseSemver(release.pluginVersion)!;
    const previous = available.get(release.pluginId);
    if (version.prerelease.length || (previous && compareSemver(version, parseSemver(previous)!) <= 0)) continue;
    available.set(release.pluginId, release.pluginVersion);
  }
  return [...available]
    .sort(([a], [b]) => compareUtf8(a, b))
    .map(([pluginId, pluginVersion]) => ({ pluginId, pluginVersion }));
}
