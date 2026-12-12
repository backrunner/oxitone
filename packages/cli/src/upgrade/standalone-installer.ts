import { execFile } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import {
  chmod,
  lstat,
  mkdir,
  open,
  readdir,
  readlink,
  realpath,
  rename,
  rm,
  symlink,
  unlink,
  writeFile,
} from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { promisify } from "node:util";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { resolveStandaloneBinDir, resolveStandaloneHome, type InstallReceipt } from "./provenance.js";

const execFileAsync = promisify(execFile);
const MAX_ARCHIVE_BYTES = 512 * 1024 * 1024;

export interface StandaloneInstallResult {
  readonly version: string;
  readonly previousVersion?: string;
  readonly installDir: string;
  readonly executablePath: string;
}

function isInside(root: string, target: string): boolean {
  const rel = relative(root, target);
  return rel === "" || (rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel));
}

async function atomicSymlink(target: string, linkPath: string): Promise<void> {
  await mkdir(dirname(linkPath), { recursive: true });
  const tempLink = `${linkPath}.tmp-${randomUUID()}`;
  await symlink(target, tempLink);
  try {
    await rename(tempLink, linkPath);
  } catch (error) {
    await unlink(tempLink).catch(() => {});
    throw error;
  }
}

async function downloadAndVerifyArchive(
  url: string,
  expectedSha256: string,
  destinationPath: string,
  timeoutMs: number,
): Promise<void> {
  const response = await fetch(url, {
    headers: { "User-Agent": "oxitone-cli-updater" },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!response.ok || !response.body) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `failed to download release archive (HTTP ${response.status})`);
  }
  await mkdir(dirname(destinationPath), { recursive: true });
  const hasher = createHash("sha256");
  let total = 0;
  const handle = await open(destinationPath, "wx");
  try {
    for await (const chunk of response.body) {
      const bytes = chunk instanceof Uint8Array ? chunk : new Uint8Array(chunk);
      total += bytes.byteLength;
      if (total > MAX_ARCHIVE_BYTES) {
        throw new OxitoneError(ErrorCode.BudgetExceeded, "release archive exceeds 512 MiB safety budget");
      }
      hasher.update(bytes);
      await handle.write(bytes);
    }
    await handle.sync();
  } finally {
    await handle.close();
  }
  const actualSha = hasher.digest("hex");
  if (actualSha !== expectedSha256.toLowerCase()) {
    await rm(destinationPath, { force: true });
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `release archive SHA-256 mismatch (expected ${expectedSha256.toLowerCase()}, got ${actualSha})`,
    );
  }
}

async function validateTarEntries(archivePath: string): Promise<void> {
  const { stdout } = await execFileAsync("tar", ["-tzf", archivePath], { maxBuffer: 16 * 1024 * 1024 });
  for (const rawEntry of stdout.split(/\r?\n/)) {
    const entry = rawEntry.trim();
    if (!entry) continue;
    if (entry.startsWith("/") || entry.includes("\\") || entry.split("/").includes("..")) {
      throw new OxitoneError(ErrorCode.InvalidProject, `unsafe path in release archive: ${entry}`);
    }
  }
}

async function assertContainedTree(rootDir: string): Promise<void> {
  const canonicalRoot = await realpath(rootDir);
  const walk = async (dir: string): Promise<void> => {
    for (const item of await readdir(dir)) {
      const full = join(dir, item);
      const info = await lstat(full);
      if (info.isSymbolicLink()) {
        const resolved = await realpath(full);
        if (!isInside(canonicalRoot, resolved)) {
          throw new OxitoneError(ErrorCode.InvalidProject, `release symlink escapes bundle root: ${full}`);
        }
      } else if (info.isDirectory()) {
        await walk(full);
      }
    }
  };
  await walk(rootDir);
}

async function verifyExtractedCodesign(stagingDir: string, env: NodeJS.ProcessEnv): Promise<void> {
  if (process.platform !== "darwin" || env.OXITONE_UPGRADE_SKIP_CODESIGN === "1") return;
  const targets = [
    join(stagingDir, "bin", "oxitone"),
    join(stagingDir, "Oxitone Preview.app"),
    join(stagingDir, "vst3", "oxitone-vst3-host"),
  ].filter((candidate) => existsSync(candidate));
  for (const target of targets) {
    try {
      await execFileAsync("codesign", ["--verify", "--deep", "--strict", target]);
    } catch (cause) {
      throw new OxitoneError(ErrorCode.AssetUnavailable, `code signature verification failed for ${target}`, {
        cause,
      });
    }
  }
}

function resolveBundleEntry(versionDir: string): string {
  const rustBin = join(versionDir, "bin", "oxitone");
  if (existsSync(rustBin)) return rustBin;
  const jsBin = join(versionDir, "cli", "dist", "index.js");
  if (existsSync(jsBin)) return jsBin;
  throw new OxitoneError(ErrorCode.InvalidProject, `extracted release bundle lacks bin/oxitone or cli/dist/index.js`);
}

async function readActiveVersionName(currentLink: string): Promise<string | undefined> {
  try {
    const target = await readlink(currentLink);
    const resolved = resolve(dirname(currentLink), target);
    return relative(join(dirname(currentLink), "versions"), resolved).split(sep)[0] || undefined;
  } catch {
    return undefined;
  }
}

export async function installStandaloneRelease(options: {
  version: string;
  archiveUrl: string;
  expectedSha256: string;
  arch?: string;
  env?: NodeJS.ProcessEnv;
  timeoutMs?: number;
}): Promise<StandaloneInstallResult> {
  const env = options.env ?? process.env;
  const home = resolveStandaloneHome(env);
  const binDir = resolveStandaloneBinDir(env);
  const versionsDir = join(home, "versions");
  const downloadsDir = join(home, "downloads");
  await mkdir(versionsDir, { recursive: true });
  await mkdir(downloadsDir, { recursive: true });

  const archiveTemp = join(downloadsDir, `oxitone-v${options.version}-${randomUUID()}.tar.gz`);
  const stagingDir = join(versionsDir, `.staging-${options.version}-${randomUUID()}`);
  const finalVersionDir = join(versionsDir, options.version);
  try {
    await downloadAndVerifyArchive(
      options.archiveUrl,
      options.expectedSha256,
      archiveTemp,
      options.timeoutMs ?? 120_000,
    );
    await validateTarEntries(archiveTemp);
    await mkdir(stagingDir, { recursive: true });
    await execFileAsync("tar", ["-xzf", archiveTemp, "-C", stagingDir]);
    await assertContainedTree(stagingDir);

    const entry = resolveBundleEntry(stagingDir);
    await chmod(entry, 0o755);
    await verifyExtractedCodesign(stagingDir, env);

    const receipt: InstallReceipt = {
      formatVersion: 1,
      channel: "standalone",
      version: options.version,
      arch: options.arch ?? process.arch,
      installedAt: new Date().toISOString(),
    };
    await writeFile(join(stagingDir, "install-receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`, "utf8");

    await rm(finalVersionDir, { recursive: true, force: true });
    await rename(stagingDir, finalVersionDir);

    const currentLink = join(home, "current");
    const previousLink = join(home, "previous");
    const previousVersion = await readActiveVersionName(currentLink);
    if (previousVersion && previousVersion !== options.version) {
      await atomicSymlink(join("versions", previousVersion), previousLink);
    }
    await atomicSymlink(join("versions", options.version), currentLink);

    const activeEntry = resolveBundleEntry(currentLink);
    const binExecutable = join(binDir, "oxitone");
    await atomicSymlink(activeEntry, binExecutable);

    return {
      version: options.version,
      ...(previousVersion ? { previousVersion } : {}),
      installDir: finalVersionDir,
      executablePath: binExecutable,
    };
  } finally {
    await rm(archiveTemp, { force: true });
    await rm(stagingDir, { recursive: true, force: true });
  }
}

export async function rollbackStandaloneRelease(
  env: NodeJS.ProcessEnv = process.env,
): Promise<StandaloneInstallResult> {
  const home = resolveStandaloneHome(env);
  const binDir = resolveStandaloneBinDir(env);
  const currentLink = join(home, "current");
  const previousLink = join(home, "previous");
  const targetVersion = await readActiveVersionName(previousLink);
  if (!targetVersion) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "no previous standalone Oxitone version available for rollback");
  }
  const targetDir = join(home, "versions", targetVersion);
  if (!existsSync(targetDir)) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `previous version directory missing: ${targetDir}`);
  }
  const currentVersion = await readActiveVersionName(currentLink);
  await atomicSymlink(join("versions", targetVersion), currentLink);
  if (currentVersion && currentVersion !== targetVersion) {
    await atomicSymlink(join("versions", currentVersion), previousLink);
  }
  const activeEntry = resolveBundleEntry(currentLink);
  const binExecutable = join(binDir, "oxitone");
  await atomicSymlink(activeEntry, binExecutable);
  return {
    version: targetVersion,
    ...(currentVersion ? { previousVersion: currentVersion } : {}),
    installDir: targetDir,
    executablePath: binExecutable,
  };
}
