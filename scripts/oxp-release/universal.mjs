import { execFileSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import {
  currentTargetId,
  defaultBinaryFilename,
  openOxp,
  sha256Hex,
  writeSolidOxp,
  inspectOxp,
} from "../../packages/oxp/dist/index.js";
import { resolveSigningConfig, signMacPath } from "../release/sign-macos.mjs";

const target = "darwin-universal";
const foreign = process.arch === "arm64" ? "x86_64-apple-darwin" : "aarch64-apple-darwin";

export function verifyArchitectures(path) {
  const archs = execFileSync("lipo", ["-archs", path], { encoding: "utf8" }).trim().split(/\s+/).sort();
  if (archs.join(" ") !== "arm64 x86_64") throw new Error("Expected a universal macOS plugin");
}

export function verifyDeveloperId(path, teamId) {
  if (!/^[A-Z0-9]{10}$/.test(teamId ?? "")) throw new Error("A pinned Apple Developer Team ID is required");
  const requirement =
    'anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = "' +
    teamId +
    '"';
  execFileSync("codesign", [
    "--verify",
    "--strict",
    "--all-architectures",
    "--test-requirement",
    "=" + requirement,
    path,
  ]);
}

async function buildBinary(directory, id, host, config) {
  const crate = ["oxitone.patina", "oxitone.bitwave"].includes(id) ? id.replace(".", "-") : "oxitone-oxp-builtin";
  const native = join(directory, "native.dylib");
  const output = join(directory, "universal", id + ".dylib");
  await writeFile(native, await host.readEntry(host.manifest.targets[currentTargetId()].entry));
  execFileSync("cargo", ["build", "--locked", "--release", "--lib", "-p", crate, "--target", foreign], {
    env: { ...process.env, OXITONE_OXP_PLUGIN_ID: id },
    stdio: "inherit",
  });
  const cross = join("target", foreign, "release", "lib" + crate.replaceAll("-", "_") + ".dylib");
  execFileSync("lipo", ["-create", native, cross, "-output", output]);
  verifyArchitectures(output);
  signMacPath(output, { config });
  if (config.hasNotary) verifyDeveloperId(output, process.env.OXP_TEAM_ID);
  return readFile(output);
}

// Keep authoring data, panels, resources, generated types and every preset byte-identical.
async function repack(host, binary, output) {
  const { manifest } = host;
  const artifact = manifest.targets[currentTargetId()];
  const entry = "binaries/" + target + "/" + defaultBinaryFilename(manifest.plugin.pluginId, target);
  const targets = { [target]: { ...artifact, entry, sha256: sha256Hex(binary) } };
  const entries = [];
  for (const { kind, path } of host.entries) {
    if (path === artifact.entry) entries.push({ kind, path: entry, data: binary, executable: true });
    else if (path === "oxp.json")
      entries.push({ kind, path, data: Buffer.from(JSON.stringify({ ...manifest, targets }, null, 2) + "\n") });
    else entries.push({ kind, path, data: await host.readEntry(path) });
  }
  await writeSolidOxp(output, entries);
  await inspectOxp(output);
}

function notarize(directory, config) {
  const zip = join(directory, "notary.zip");
  execFileSync("ditto", ["-c", "-k", "--keepParent", join(directory, "universal"), zip]);
  const auth = config.notaryProfile
    ? ["--keychain-profile", config.notaryProfile, ...(config.keychain ? ["--keychain", config.keychain] : [])]
    : ["--key", config.notaryKeyPath, "--key-id", config.notaryKeyId, "--issuer", config.notaryIssuer];
  const result = JSON.parse(
    execFileSync("xcrun", ["notarytool", "submit", zip, ...auth, "--wait", "--output-format", "json"], {
      encoding: "utf8",
    }),
  );
  if (result.status !== "Accepted") throw new Error("Apple rejected OXP batch " + result.id);
  console.log("Apple accepted OXP batch", result.id);
}

export async function universalPlugins(directory, ids, signed) {
  const config = resolveSigningConfig(signed ? process.env : {});
  if (signed && !config.hasNotary) throw new Error("Release requires Developer ID signing and notarization");
  await mkdir(join(directory, "universal"));
  for (const id of ids) {
    const host = await openOxp(join(directory, "host", id + ".oxp"));
    await host.verify();
    if (host.manifest.plugin.pluginId !== id) throw new Error("Host binary identity mismatch");
    console.log("Building universal", id);
    const binary = await buildBinary(directory, id, host, config);
    await repack(host, binary, join(directory, id + ".oxp"));
  }
  if (signed) notarize(directory, config);
}
