import { createHash } from "node:crypto";
import { chmod, lstat, mkdir, readdir, readFile, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative } from "node:path";
import { ErrorCode, type OxpManifest } from "@oxitone/protocol";
import {
  MAX_ENTRIES,
  MAX_ENTRY_BYTES,
  MAX_MANIFEST_BYTES,
  checkPathCollisions,
  compareUtf8,
  oxpError,
  parseOxpManifestBytes,
  sha256Hex,
  uniqueTempSuffix,
  validateEntryPath,
  type OxpPackageEntry,
} from "./format.js";
import { verifyManifestDigests } from "./solid-parse.js";

export interface BundleOxpHandle {
  readonly path: string;
  readonly format: "bundle";
  readonly manifest: OxpManifest;
  readonly oxpSha256: string;
  readonly entryHashes: ReadonlyMap<string, string>;
  readEntry(relPath: string): Promise<Buffer>;
  verify(): Promise<void>;
}

function isInsideDir(root: string, target: string): boolean {
  const rel = relative(root, target);
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
}

function canonicalBundleDigest(entryHashes: Map<string, string>): string {
  const hash = createHash("sha256");
  const sorted = [...entryHashes.keys()].sort(compareUtf8);
  for (const rel of sorted) {
    hash.update(`${rel}:${entryHashes.get(rel)!}\n`, "utf8");
  }
  return hash.digest("hex");
}

async function assertNoSymlinkSegments(root: string, relPath: string): Promise<string> {
  let current = root;
  for (const seg of relPath.split("/")) {
    current = join(current, seg);
    const lst = await lstat(current);
    if (lst.isSymbolicLink()) {
      throw oxpError(`OXP bundle cannot contain symlinks: ${JSON.stringify(relPath)}`);
    }
  }
  const canonical = await realpath(current);
  if (!isInsideDir(root, canonical)) {
    throw oxpError(`OXP bundle entry escapes root: ${JSON.stringify(relPath)}`);
  }
  return current;
}

async function collectBundleFiles(dir: string, prefix: string, out: Map<string, string>): Promise<void> {
  const names = (await readdir(dir)).sort(compareUtf8);
  for (const name of names) {
    if (name === ".DS_Store") continue;
    const full = join(dir, name);
    const lst = await lstat(full);
    if (lst.isSymbolicLink()) {
      throw oxpError(`OXP bundle cannot contain symlinks: ${JSON.stringify(name)}`);
    }
    const rel = prefix.length === 0 ? name : `${prefix}/${name}`;
    if (lst.isDirectory()) {
      await collectBundleFiles(full, rel, out);
    } else if (lst.isFile()) {
      validateEntryPath(rel);
      if (out.size >= MAX_ENTRIES) throw oxpError("OXP bundle exceeds max entry count");
      if (lst.size > MAX_ENTRY_BYTES) {
        throw oxpError(`OXP bundle entry exceeds size budget: ${JSON.stringify(rel)}`);
      }
      const bytes = await readFile(full);
      out.set(rel, sha256Hex(bytes));
    } else {
      throw oxpError(`OXP bundle cannot contain special file: ${JSON.stringify(rel)}`);
    }
  }
}

export async function readBundleManifestFast(dirPath: string): Promise<OxpManifest> {
  const canonicalRoot = await realpath(dirPath);
  const manifestPath = join(canonicalRoot, "oxp.json");
  let lst;
  try {
    lst = await lstat(manifestPath);
  } catch {
    throw oxpError("OXP bundle is missing oxp.json");
  }
  if (!lst.isFile()) {
    throw oxpError("OXP bundle oxp.json must be a regular file");
  }
  if (lst.size === 0 || lst.size > MAX_MANIFEST_BYTES) {
    throw oxpError("OXP bundle oxp.json size out of bounds");
  }
  const bytes = await readFile(manifestPath);
  return parseOxpManifestBytes(bytes);
}

export async function openBundleOxp(dirPath: string): Promise<BundleOxpHandle> {
  const canonicalRoot = await realpath(dirPath);
  const st = await stat(canonicalRoot);
  if (!st.isDirectory()) throw oxpError("OXP bundle path is not a directory");
  const manifest = await readBundleManifestFast(canonicalRoot);
  const entryHashes = new Map<string, string>();
  await collectBundleFiles(canonicalRoot, "", entryHashes);
  if (!entryHashes.has("oxp.json")) throw oxpError("OXP bundle is missing oxp.json");
  const bundleSha = canonicalBundleDigest(entryHashes);

  return {
    path: canonicalRoot,
    format: "bundle",
    manifest,
    oxpSha256: bundleSha,
    entryHashes,
    async readEntry(relPath: string): Promise<Buffer> {
      validateEntryPath(relPath);
      const expected = entryHashes.get(relPath);
      if (!expected) {
        throw oxpError(`missing OXP entry ${JSON.stringify(relPath)}`, ErrorCode.AssetUnavailable);
      }
      const target = await assertNoSymlinkSegments(canonicalRoot, relPath);
      const lst = await lstat(target);
      if (!lst.isFile()) {
        throw oxpError(`OXP bundle entry is not a regular file: ${JSON.stringify(relPath)}`);
      }
      if (lst.size > MAX_ENTRY_BYTES) {
        throw oxpError(`OXP bundle entry exceeds size budget: ${JSON.stringify(relPath)}`);
      }
      const bytes = await readFile(target);
      if (sha256Hex(bytes) !== expected) {
        throw oxpError(`OXP bundle entry changed on disk: ${JSON.stringify(relPath)}`);
      }
      return bytes;
    },
    async verify(): Promise<void> {
      const liveHashes = new Map<string, string>();
      await collectBundleFiles(canonicalRoot, "", liveHashes);
      if (!liveHashes.has("oxp.json")) throw oxpError("OXP bundle is missing oxp.json");
      const liveSha = canonicalBundleDigest(liveHashes);
      if (liveSha !== bundleSha) {
        throw oxpError("OXP bundle changed on disk during verification");
      }
      verifyManifestDigests(manifest, (p) => liveHashes.get(p));
    },
  };
}

export async function writeBundleOxp(outputDir: string, entries: OxpPackageEntry[]): Promise<string> {
  if (entries.length === 0 || entries.length > MAX_ENTRIES) {
    throw oxpError("OXP bundle entry count out of bounds");
  }
  const hashes = new Map<string, string>();
  for (const entry of entries) {
    validateEntryPath(entry.path);
    if (entry.path.split("/").includes(".DS_Store")) {
      throw oxpError(`OXP bundle cannot include reserved entry ${JSON.stringify(entry.path)}`);
    }
    if (entry.data.length > MAX_ENTRY_BYTES) {
      throw oxpError(`OXP bundle entry exceeds size budget: ${JSON.stringify(entry.path)}`);
    }
    if (entry.path === "oxp.json" && (entry.data.length === 0 || entry.data.length > MAX_MANIFEST_BYTES)) {
      throw oxpError("OXP bundle oxp.json size out of bounds");
    }
    hashes.set(entry.path, sha256Hex(entry.data));
  }
  checkPathCollisions(entries.map((e) => e.path));
  if (!hashes.has("oxp.json")) throw oxpError("OXP bundle requires oxp.json");

  await mkdir(dirname(outputDir), { recursive: true });
  const staging = `${outputDir}.stage.${uniqueTempSuffix()}`;
  try {
    await mkdir(staging, { recursive: false });
    for (const entry of entries) {
      const dest = join(staging, entry.path);
      await mkdir(dirname(dest), { recursive: true });
      await writeFile(dest, entry.data);
      if (entry.executable && process.platform !== "win32") {
        await chmod(dest, 0o755);
      }
    }
    await rm(outputDir, { recursive: true, force: true });
    await rename(staging, outputDir);
  } catch (err) {
    await rm(staging, { recursive: true, force: true }).catch(() => {});
    throw err;
  }
  return canonicalBundleDigest(hashes);
}
