import { gunzipSync } from "node:zlib";
import { isDeepStrictEqual } from "node:util";
import { link, mkdtemp, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { oxpError, decodeUtf8Strict } from "../format.js";
import { generatePluginDts } from "../typegen.js";
import { ARCHIVE_LIMIT, inspectDistributable, npmManifest, parseOxpPackageSpec } from "./profile.js";

const allowed = new Set(["package.json", "plugin.oxp", "index.d.ts", "README.md", "LICENSE"]);

function octal(field: Buffer) {
  const value = field.toString("latin1").replace(/[\0 ]+$/, "");
  if (!/^[0-7]+$/.test(value)) throw oxpError("Invalid npm tar header");
  return Number.parseInt(value, 8);
}

// Only the flat regular files emitted by npm pack. Never extract archive paths, links or extended headers.
export function unpackOxpTar(bytes: Buffer) {
  if (bytes.length > ARCHIVE_LIMIT) throw oxpError("Oversized npm archive");
  const tar = gunzipSync(bytes, { maxOutputLength: ARCHIVE_LIMIT });
  const files = new Map<string, Buffer>();
  let offset = 0;
  while (offset + 512 <= tar.length) {
    const header = tar.subarray(offset, offset + 512);
    if (header.every((byte) => !byte)) break;
    const end = header.indexOf(0);
    const path = header.toString("latin1", 0, end);
    const name = path.slice(8);
    const checksum = header.reduce((n, b, i) => n + (i >= 148 && i < 156 ? 32 : b), 0);
    if (
      end < 0 ||
      end >= 100 ||
      !path.startsWith("package/") ||
      !allowed.has(name) ||
      files.has(name) ||
      header[156] !== 48 ||
      header.subarray(157, 257).some(Boolean) ||
      header.subarray(345, 500).some(Boolean) ||
      checksum !== octal(header.subarray(148, 156))
    )
      throw oxpError("Unexpected or duplicate npm tar entry");
    const size = octal(header.subarray(124, 136));
    offset += 512;
    if (offset + size > tar.length) throw oxpError("Truncated npm file");
    files.set(name, tar.subarray(offset, offset + size));
    offset += Math.ceil(size / 512) * 512;
  }
  if (
    offset + 1024 > tar.length ||
    tar.subarray(offset).some(Boolean) ||
    !files.has("plugin.oxp") ||
    !files.has("package.json")
  )
    throw oxpError("Incomplete npm OXP archive");
  return files;
}

export function npmIntegrity(bytes: Buffer) {
  return "sha512-" + createHash("sha512").update(bytes).digest("base64");
}

export async function verifyOxpTarball(bytes: Buffer, spec: string, directory: string, integrity: string) {
  const { pluginId, version } = parseOxpPackageSpec(spec);
  if (npmIntegrity(bytes) !== integrity) throw oxpError("npm SHA-512 integrity mismatch");
  const files = unpackOxpTar(bytes);
  const manifest = JSON.parse(decodeUtf8Strict(files.get("package.json")!, "npm package.json"));
  const repository = /^git\+https:\/\/github\.com\/(.+)\.git$/.exec(manifest?.repository?.url)?.[1];
  if (!repository) throw oxpError("Missing OXP repository");
  const path = join(directory, pluginId + "@" + version + ".oxp");
  const staging = await mkdtemp(join(directory, ".oxp-npm-"));
  try {
    const file = join(staging, "payload");
    await writeFile(file, files.get("plugin.oxp")!, { flag: "wx", mode: 0o600 });
    const pkg = await inspectDistributable(file);
    const p = pkg.manifest.plugin;
    if (
      p.pluginId !== pluginId ||
      p.pluginVersion !== version ||
      !isDeepStrictEqual(manifest, npmManifest(p, repository))
    )
      throw oxpError("Unexpected npm metadata or OXP identity");
    if (!files.get("index.d.ts")?.equals(Buffer.from(generatePluginDts(p, p.displayName))))
      throw oxpError("Unexpected OXP type declarations");
    await link(file, path);
    return { pkg: { ...pkg, path }, repository, integrity };
  } finally {
    await rm(staging, { force: true, recursive: true });
  }
}
