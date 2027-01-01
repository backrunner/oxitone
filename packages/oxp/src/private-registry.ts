import { createPrivateKey, sign, type KeyObject } from "node:crypto";
import { copyFile, mkdir, mkdtemp, readdir, rename, rm, lstat, realpath, writeFile } from "node:fs/promises";
import { join, resolve, sep } from "node:path";
import { ErrorCode, oxpRegistryAccessSchema, type OxpRegistryAccess, type OxpRelease } from "@oxitone/protocol";
import { compareUtf8, oxpError } from "./format.js";
import { inspectOxp } from "./package.js";
import { parseOxpRegistry, releaseFromPackage } from "./registry.js";
import { MAX_REGISTRY_BYTES } from "./registry-source.js";

export interface PrivateOxpRegistryOptions {
  outputDirectory: string;
  access: OxpRegistryAccess;
  signingKey: KeyObject | string;
}

/** Build one immutable product directory for a static origin behind an authentication handler. */
export async function writePrivateOxpRegistry(input: string, options: PrivateOxpRegistryOptions) {
  const policy = oxpRegistryAccessSchema.safeParse(options.access);
  if (!policy.success) throw oxpError("Invalid OXP product policy", ErrorCode.InvalidProject);
  const access = policy.data;
  let key: KeyObject;
  try {
    key = typeof options.signingKey === "string" ? createPrivateKey(options.signingKey) : options.signingKey;
    if (key.type !== "private" || key.asymmetricKeyType !== "ed25519") throw new Error();
  } catch {
    throw oxpError("Expected an Ed25519 registry signing key", ErrorCode.InvalidProject);
  }
  const source = await realpath(input);
  const output = resolve(options.outputDirectory);
  await mkdir(output, { recursive: true });
  const assets = await realpath(output);
  if (source === assets || source.startsWith(assets + sep))
    throw oxpError("Keep private OXP input files outside the asset directory", ErrorCode.InvalidProject);
  const parent = join(output, "v1");
  const destination = join(parent, access.productId);
  const files = (await readdir(source, { withFileTypes: true }))
    .filter((f) => f.isFile() && f.name.endsWith(".oxp"))
    .map((f) => f.name)
    .sort(compareUtf8);
  if (!files.length && !access.revoked?.length)
    throw oxpError("No solid OXP releases found", ErrorCode.AssetUnavailable);
  await mkdir(parent, { recursive: true });
  if (!(await lstat(parent)).isDirectory()) throw oxpError("Refusing a linked product directory");
  if ((await readdir(parent)).includes(access.productId))
    throw oxpError("Choose a fresh directory for the product build", ErrorCode.PluginTaskConflict);
  const stage = await mkdtemp(join(parent, ".building-"));
  try {
    const releases: OxpRelease[] = [];
    for (const file of files) {
      const path = join(source, file);
      const info = await lstat(path);
      if (!info.isFile() || info.size > 25 * 1024 ** 2)
        throw oxpError("OXP exceeds the Worker asset limit", ErrorCode.BudgetExceeded);
      const payload = join(stage, "payload");
      await copyFile(path, payload);
      const pkg = await inspectOxp(payload);
      const name = pkg.oxpSha256 + ".oxp";
      await rename(payload, join(stage, name));
      releases.push(releaseFromPackage(pkg, name));
    }
    const registry = parseOxpRegistry({ formatVersion: 1, access, releases });
    const bytes = Buffer.from(JSON.stringify(registry) + "\n");
    if (bytes.length > MAX_REGISTRY_BYTES) throw oxpError("OXP registry too large", ErrorCode.BudgetExceeded);
    await writeFile(join(stage, "registry.json"), bytes);
    await writeFile(join(stage, "registry.json.sig"), sign(null, bytes, key));
    await rename(stage, destination);
    return { path: join(destination, "registry.json"), productId: access.productId, releases: releases.length };
  } finally {
    await rm(stage, { force: true, recursive: true });
  }
}
