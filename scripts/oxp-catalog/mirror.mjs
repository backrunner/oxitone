import { createPrivateKey, sign, verify } from "node:crypto";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { downloadOxpNpm, openOxp, parseOxpRegistry, releaseFromPackage } from "../../packages/oxp/dist/index.js";
import { verifyArchitectures, verifyDeveloperId } from "../oxp-release/universal.mjs";
import { checkProvenance } from "./provenance.mjs";

export async function verifyRelease({ release, policy }, directory, output) {
  const { pkg, repository } = await downloadOxpNpm(release.spec, directory, release.integrity);
  if (pkg.oxpSha256 !== release.oxpSha256 || repository !== policy.repository)
    throw new Error("Release metadata or digest mismatch " + release.spec);
  await checkProvenance(release, policy);
  const handle = await openOxp(pkg.path);
  const target = handle.manifest.targets["darwin-universal"];
  if (pkg.targets.length !== 1 || !target) throw new Error("Catalog currently requires a universal macOS release");
  const dylib = join(directory, "check.dylib");
  await writeFile(dylib, await handle.readEntry(target.entry), { flag: "wx" });
  verifyArchitectures(dylib);
  verifyDeveloperId(dylib, policy.teamId);
  const filename = pkg.oxpSha256 + ".oxp";
  await copyFile(pkg.path, join(output, filename));
  return releaseFromPackage(pkg, filename);
}

export async function writeIndex(output, releases, catalog) {
  const index = parseOxpRegistry({ formatVersion: 1, releases, catalog });
  const bytes = Buffer.from(JSON.stringify(index) + "\n");
  if (bytes.length > 4 * 1024 ** 2) throw new Error("Registry exceeds client budget");
  await writeFile(join(output, "registry.json"), bytes, { flag: "wx" });
  await writeFile(
    join(output, "_headers"),
    [
      "/registry.json",
      "  Cache-Control: no-store",
      "/registry.json.sig",
      "  Cache-Control: no-store",
      "/*",
      "  X-Content-Type-Options: nosniff",
      "",
    ].join("\n"),
    { flag: "wx" },
  );
}

export async function buildCatalog(output, { active, catalog }) {
  await mkdir(output);
  const releases = [];
  for (const item of active) {
    const directory = await mkdtemp(join(tmpdir(), "oxp-review-"));
    try {
      console.log("Verifying", item.release.spec);
      releases.push(await verifyRelease(item, directory, output));
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  }
  await writeIndex(output, releases, catalog);
  console.log("Catalog ready", output, releases.length, "releases");
}

export async function signCatalog(output, keyPem, publicPem) {
  if (!keyPem || !publicPem) throw new Error("The registry signing key pair is required");
  const key = createPrivateKey(keyPem);
  if (key.asymmetricKeyType !== "ed25519") throw new Error("Expected Ed25519");
  const path = join(output, "registry.json");
  const bytes = await readFile(path);
  const registry = parseOxpRegistry(JSON.parse(bytes));
  if (!registry.catalog) throw new Error("Missing publisher policy");
  const signature = sign(null, bytes, key);
  if (!verify(null, bytes, publicPem, signature)) throw new Error("Wrong registry signing key");
  await writeFile(path + ".sig", signature, { flag: "wx" });
}
