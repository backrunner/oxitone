import { readFile } from "node:fs/promises";
import { parseOxpPackageSpec, oxpPackageName } from "../../packages/oxp/dist/index.js";
import { compareSemver, parseSemver } from "../../packages/protocol/dist/index.js";

export async function readPlan(name) {
  const value = JSON.parse(await readFile("registry/" + name + ".json", "utf8"));
  if (value?.formatVersion !== 1) throw new Error("Unsupported " + name + " format");
  return value;
}

export function selectVersions(official, ledger, selection) {
  const entries = Object.entries(official.versions);
  const all = new Map();
  for (const [id, version] of entries) {
    const name = oxpPackageName(id);
    if (!id.startsWith("oxitone.") || typeof version !== "string" || version.includes("-"))
      throw new Error("Invalid official stable release " + id);
    all.set(id, parseOxpPackageSpec(name + "@" + version));
  }
  const ids = selection === undefined ? [...all.keys()] : [...new Set(selection.split(",").map((x) => x.trim()))];
  const history = ledger.releases.map((r) => parseOxpPackageSpec(r.spec));
  return ids.map((id) => {
    const plugin = all.get(id);
    if (!plugin) throw new Error("Unknown official OXP ID " + id);
    const { name, version } = plugin;
    let state = "pending";
    for (const previous of history.filter((r) => r.name === name)) {
      const order = compareSemver(parseSemver(version), parseSemver(previous.version));
      if (order < 0) throw new Error("Cannot downgrade " + name);
      if (order === 0) state = "recorded";
    }
    const spec = name + "@" + version;
    if (ledger.revoked.includes(spec)) state = "revoked";
    return { id, spec, state };
  });
}

// A 404 is a candidate, not proof of ownership or permission to publish.
export async function reconcileNpm(plan) {
  for (const row of plan) {
    if (row.state !== "pending") continue;
    const { name, version } = parseOxpPackageSpec(row.spec);
    const res = await fetch("https://registry.npmjs.org/" + name.replace("/", "%2f") + "/" + version, {
      signal: AbortSignal.timeout(15000),
      redirect: "error",
    });
    if (res.status === 404) {
      await res.body?.cancel();
      continue;
    }
    if (res.status !== 200) throw new Error("npm lookup failed for " + row.spec + " HTTP " + res.status);
    const found = await res.json();
    if (found?.name !== name || found.version !== version) throw new Error("Unexpected npm identity");
    row.state = "awaiting-review";
  }
  return plan;
}
