import { lstat } from "node:fs/promises";
import { parseSemver, pluginIdSchema, type OxpManifest } from "@oxitone/protocol";
import { oxpError } from "../format.js";
import { openOxp, inspectOxp } from "../package.js";

export const NPM_REGISTRY = "https://registry.npmjs.org/";
export const OFFICIAL_REPO = "backrunner/oxitone";
export const OXP_LIMIT = 25 * 1024 ** 2;
export const ARCHIVE_LIMIT = OXP_LIMIT + 1024 ** 2;
const component = "[a-z0-9][a-z0-9-]*";
const spec = new RegExp("^@(" + component + ")/oxp-(" + component + ")@([^@]+)$");

export function oxpPackageName(id: string) {
  if (!pluginIdSchema.safeParse(id).success || !/^[a-z0-9][a-z0-9-]*\.[a-z0-9][a-z0-9-]*$/.test(id))
    throw oxpError("npm OXP IDs must be lowercase scope.slug");
  return "@" + id.replace(".", "/oxp-");
}

export function parseOxpPackageSpec(value: string) {
  const match = spec.exec(value);
  const version = match?.[3];
  if (
    !match ||
    !version ||
    version.trim() !== version ||
    version.includes("+") ||
    version.length > 128 ||
    !parseSemver(version)
  )
    throw oxpError("Use an exact @scope/oxp-name@version without build metadata");
  const pluginId = match[1] + "." + match[2];
  return { pluginId, name: oxpPackageName(pluginId), version };
}

export function npmManifest(plugin: OxpManifest["plugin"], repository: string) {
  const { name, version } = parseOxpPackageSpec(oxpPackageName(plugin.pluginId) + "@" + plugin.pluginVersion);
  if (!/^[a-zA-Z0-9-]+\/[a-zA-Z0-9_][a-zA-Z0-9_.-]*$/.test(repository) || repository.endsWith(".git"))
    throw oxpError("Expected a GitHub owner/repository for OXP publishing");
  if (name.startsWith("@oxitone/") && repository !== OFFICIAL_REPO) throw oxpError("Reserved Oxitone namespace");
  return {
    name,
    version,
    license: plugin.license ?? "UNLICENSED",
    repository: { type: "git", url: "git+https://github.com/" + repository + ".git" },
    keywords: ["oxitone-plugin", "oxp", plugin.kind],
    files: ["plugin.oxp", "index.d.ts"],
    types: "./index.d.ts",
    exports: { ".": { types: "./index.d.ts" }, "./plugin.oxp": "./plugin.oxp" },
    oxitone: { formatVersion: 1, pluginId: plugin.pluginId, file: "./plugin.oxp" },
  };
}

export async function inspectDistributable(path: string) {
  const st = await lstat(path);
  if (!st.isFile() || st.size > OXP_LIMIT) throw oxpError("npm requires a solid OXP of at most 25 MiB");
  const pkg = await openOxp(path);
  if (pkg.format !== "solid" || pkg.entries.reduce((n, e) => n + e.uncompressedSize, 0) > 128 * 1024 ** 2)
    throw oxpError("Expanded OXP exceeds the npm budget");
  return inspectOxp(path);
}
