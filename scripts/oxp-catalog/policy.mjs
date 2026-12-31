import { isDeepStrictEqual } from "node:util";
import { oxpPackageName, parseOxpPackageSpec } from "../../packages/oxp/dist/index.js";
import { compareSemver, parseSemver } from "../../packages/protocol/dist/index.js";

function keys(value, names) {
  if (!value || !isDeepStrictEqual(Object.keys(value).sort(), names.sort()))
    throw new Error("Unexpected catalog fields");
}

export function validateLedger(ledger, previous) {
  keys(ledger, ["formatVersion", "releases", "revoked"]);
  if (
    ledger.formatVersion !== 1 ||
    !Array.isArray(ledger.releases) ||
    !Array.isArray(ledger.revoked) ||
    ledger.releases.length > 4096
  )
    throw new Error("Invalid catalog ledger");
  const specs = new Set();
  const hashes = new Set();
  for (const entry of ledger.releases) {
    keys(entry, ["spec", "integrity", "oxpSha256"]);
    const { spec, integrity, oxpSha256 } = entry;
    parseOxpPackageSpec(spec);
    if (
      !/^sha512-[A-Za-z0-9+/]{86}==$/.test(integrity) ||
      !/^[a-f0-9]{64}$/.test(oxpSha256) ||
      hashes.has(oxpSha256) ||
      specs.has(spec)
    )
      throw new Error("Invalid or duplicate catalog release " + spec);
    specs.add(spec);
    hashes.add(oxpSha256);
  }
  if (ledger.revoked.some((spec) => !specs.has(spec)) || new Set(ledger.revoked).size !== ledger.revoked.length)
    throw new Error("Unknown or duplicate withdrawal");
  if (previous) {
    validateLedger(previous);
    for (const field of ["releases", "revoked"]) {
      if (!isDeepStrictEqual(previous[field], ledger[field].slice(0, previous[field].length)))
        throw new Error("Catalog history is append-only");
    }
  }
}

function checkOwner(owner, official) {
  keys(owner, ["repository", "workflow", "ref", "redistribute", "autoUpdate", ...(official ? [] : ["teamId"])]);
  if (
    !/^[a-zA-Z0-9-]+\/[a-zA-Z0-9_][a-zA-Z0-9_.-]*$/.test(owner.repository) ||
    !/^[\w-]+\.ya?ml$/.test(owner.workflow) ||
    !/^refs\/heads\/[\w-]+$/.test(owner.ref) ||
    owner.redistribute !== true ||
    typeof owner.autoUpdate !== "boolean" ||
    (!official && !/^[A-Z0-9]{10}$/.test(owner.teamId))
  )
    throw new Error("Invalid publisher, permission or team");
  if (
    official &&
    (owner.repository !== "backrunner/oxitone" ||
      owner.workflow !== "oxp-publish.yml" ||
      owner.ref !== "refs/heads/main")
  )
    throw new Error("Official publishing identity mismatch");
}

export function reviewPolicy(official, owners, ledger, teamId) {
  validateLedger(ledger);
  keys(owners, ["formatVersion", "official", "verified", "blocked"]);
  keys(official, ["formatVersion", "versions"]);
  if (official.formatVersion !== 1 || owners.formatVersion !== 1 || !Array.isArray(owners.blocked))
    throw new Error("Invalid policy");
  checkOwner(owners.official, true);
  const publishers = [];
  const policies = new Map();
  const register = (pluginId, owner, tier) => {
    oxpPackageName(pluginId);
    const scope = "@" + pluginId.split(".")[0];
    const blocked = owners.blocked.includes(scope) || owners.blocked.includes(pluginId);
    policies.set(pluginId, { ...owner, blocked });
    publishers.push({ pluginId, tier, blocked, autoUpdate: owner.autoUpdate });
  };
  for (const [id, version] of Object.entries(official.versions)) {
    if (!id.startsWith("oxitone.")) throw new Error("Official scope mismatch");
    parseOxpPackageSpec(oxpPackageName(id) + "@" + version);
    register(id, { ...owners.official, teamId }, "official");
  }
  for (const [id, owner] of Object.entries(owners.verified)) {
    if (id.startsWith("oxitone.")) throw new Error("Reserved scope");
    checkOwner(owner, false);
    register(id, owner, "verified");
  }
  for (const block of owners.blocked) {
    if (!/^@[a-z0-9][a-z0-9-]*$/.test(block) && !publishers.some((p) => p.pluginId === block))
      throw new Error("Unknown publisher block");
  }
  const active = [],
    revoked = [];
  for (const release of ledger.releases) {
    const { pluginId, version } = parseOxpPackageSpec(release.spec);
    const policy = policies.get(pluginId);
    if (!policy) throw new Error("Unapproved OXP publisher " + pluginId);
    if (
      pluginId.startsWith("oxitone.") &&
      compareSemver(parseSemver(version), parseSemver(official.versions[pluginId])) > 0
    )
      throw new Error("Version exceeds official plan");
    if (ledger.revoked.includes(release.spec))
      revoked.push({ pluginId, pluginVersion: version, oxpSha256: release.oxpSha256 });
    else if (!policy.blocked) active.push({ release, policy });
  }
  return {
    active,
    catalog: { publishers, revoked, blockedScopes: owners.blocked.filter((block) => block.startsWith("@")) },
  };
}
