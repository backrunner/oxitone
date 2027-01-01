import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { OXP_HOST_VERSION, currentHostTargets, fetchOxpRelease, readOxpRegistry, revokedOxp } from "@oxitone/oxp";
import { ErrorCode, OxitoneError, pluginVersionSchema, pluginIdSchema, supportsPluginHost } from "@oxitone/protocol";
import { readSettings } from "./settings.js";
import { profiles, includesPlugin, invalid, findSource } from "./sources.js";

export async function installFromRegistry(name: string, spec: string, install: (path: string) => Promise<void>) {
  const at = spec.lastIndexOf("@");
  const id = spec.slice(0, at);
  const version = spec.slice(at + 1);
  if (at <= 0 || !pluginIdSchema.safeParse(id).success || !pluginVersionSchema.safeParse(version).success)
    invalid("Use pluginId@exactVersion with --source");
  const source = findSource(profiles(await readSettings()), name);
  if (!includesPlugin(source, id)) invalid("The selected source is not bound to this plugin ID");
  const index = await readOxpRegistry(source);
  const candidates = index.releases.filter(
    (r) => r.pluginId === id && r.pluginVersion === version && supportsPluginHost(r, OXP_HOST_VERSION),
  );
  const release = currentHostTargets()
    .map((t) => candidates.find((r) => r.targets[t]))
    .find(Boolean);
  if (!release || revokedOxp(index, id, version, release.oxpSha256) || (id.startsWith("oxitone.") && !index.catalog))
    throw new OxitoneError(ErrorCode.AssetUnavailable, "No approved release matches this ID, version and platform");
  const dir = await mkdtemp(join(tmpdir(), "oxp-install-"));
  try {
    const file = join(dir, spec + ".oxp");
    await fetchOxpRelease(source, release, file);
    return await install(file);
  } finally {
    await rm(dir, { force: true, recursive: true });
  }
}
