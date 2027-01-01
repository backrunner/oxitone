import { randomUUID } from "node:crypto";
import { readdir, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { oxpError } from "./format.js";
import { createOxpRegistry } from "./registry.js";
import { MAX_REGISTRY_BYTES, readOxpRegistry } from "./registry-source.js";

/** Publish a verified index of regular sibling files, preserving malformed or newer metadata. */
export async function writeOxpRegistry(directory: string, include?: ReadonlySet<string>) {
  const path = join(directory, "registry.json");
  const files = await readdir(directory, { withFileTypes: true });
  if (files.some((f) => f.name === "registry.json.sig")) throw oxpError("Refusing to overwrite a signed registry");
  if (files.some((f) => f.name === "registry.json")) {
    const previous = await readOxpRegistry({ registry: path });
    if (previous.catalog) throw oxpError("Use the review workflow to update a protected registry");
  }
  const paths = files
    .filter((f) => f.isFile() && f.name.endsWith(".oxp") && (!include || include.has(f.name)))
    .map((f) => join(directory, f.name));
  if (!paths.length) throw oxpError("No solid OXP releases found", ErrorCode.AssetUnavailable);
  const registry = await createOxpRegistry(paths);
  const bytes = Buffer.from(JSON.stringify(registry) + "\n");
  if (bytes.length > MAX_REGISTRY_BYTES) throw oxpError("OXP registry too large", ErrorCode.BudgetExceeded);
  const temp = `${path}.${randomUUID()}.tmp`;
  try {
    await writeFile(temp, bytes, { flag: "wx" });
    await rename(temp, path);
  } catch (error) {
    throw new OxitoneError(ErrorCode.PluginInstallFailed, "Failed to publish OXP registry", { cause: error });
  } finally {
    await rm(temp, { force: true });
  }
  return { path, releases: registry.releases.length };
}
