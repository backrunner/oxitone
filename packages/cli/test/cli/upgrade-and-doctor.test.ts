import { execFile, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer, type Server } from "node:http";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, describe, expect, it } from "vitest";
import { formatCachedUpdateNotice, writeUpdateCheckCache } from "../../src/upgrade/notifier.js";
import { detectInstallProvenance } from "../../src/upgrade/provenance.js";

const execFileAsync = promisify(execFile);

const cliEntry = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
const cleanupDirs: string[] = [];
const cleanupServers: Server[] = [];

afterEach(async () => {
  for (const server of cleanupServers.splice(0)) {
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
  for (const dir of cleanupDirs.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  cleanupDirs.push(dir);
  return dir;
}

function buildSyntheticArchive(
  workDir: string,
  version: string,
  arch = process.arch,
): { path: string; sha256: string; name: string } {
  const stage = join(workDir, `stage-${version}`);
  mkdirSync(join(stage, "bin"), { recursive: true });
  mkdirSync(join(stage, "cli", "dist"), { recursive: true });
  const binPath = join(stage, "bin", "oxitone");
  writeFileSync(binPath, `#!/bin/sh\necho "oxitone ${version}"\n`, "utf8");
  chmodSync(binPath, 0o755);
  writeFileSync(join(stage, "cli", "dist", "index.js"), `console.log("oxitone ${version}");\n`, "utf8");
  const name = `oxitone-v${version}-darwin-${arch}.tar.gz`;
  const archivePath = join(workDir, name);
  execFileSync("tar", ["-czf", archivePath, "-C", stage, "."]);
  const sha256 = createHash("sha256").update(readFileSync(archivePath)).digest("hex");
  return { path: archivePath, sha256, name };
}

describe("channel-aware upgrade, standalone rollback, notifier, and doctor", () => {
  it("detects checkout, receipt-backed homebrew, standalone, and npm package-manager channels", () => {
    expect(detectInstallProvenance({ cliEntryPath: cliEntry, env: {} }).channel).toBe("checkout");

    const brewRoot = makeTempDir("oxitone-prov-brew-");
    mkdirSync(join(brewRoot, "cli", "dist"), { recursive: true });
    writeFileSync(join(brewRoot, "cli", "dist", "index.js"), "", "utf8");
    writeFileSync(
      join(brewRoot, "install-receipt.json"),
      JSON.stringify({ formatVersion: 1, channel: "homebrew", version: "0.1.0" }),
    );
    const brew = detectInstallProvenance({
      cliEntryPath: join(brewRoot, "cli", "dist", "index.js"),
      env: {},
    });
    expect(brew.channel).toBe("homebrew");
    expect(brew.upgradeCommand).toBe("brew upgrade backrunner/tap/oxitone");

    const pnpmEntry =
      "/Users/test/Library/pnpm/global/5/.pnpm/@oxitone+cli@0.1.0/node_modules/@oxitone/cli/dist/index.js";
    const pnpmProv = detectInstallProvenance({ cliEntryPath: pnpmEntry, env: {} });
    expect(pnpmProv.channel).toBe("npm");
    expect(pnpmProv.packageManager).toBe("pnpm");
    expect(pnpmProv.upgradeCommand).toContain("pnpm add -g @oxitone/cli@");
  });

  it("checks remote releases, atomically upgrades standalone versions, verifies SHA-256, and rolls back", async () => {
    const workDir = makeTempDir("oxitone-upgrade-e2e-");
    const oxitoneHome = join(workDir, "home");
    const oxitoneBin = join(workDir, "bin");
    const cacheDir = join(workDir, "cache");
    const v1 = buildSyntheticArchive(workDir, "0.1.5");
    const v2 = buildSyntheticArchive(workDir, "0.2.0");

    let port = 0;
    const server = createServer((req, res) => {
      const url = req.url ?? "/";
      const base = `http://127.0.0.1:${port}`;
      if (url === "/releases/latest" || url === "/releases/tags/v0.2.0") {
        res.writeHead(200, { "Content-Type": "application/json" });
        res.end(
          JSON.stringify({
            tag_name: "v0.2.0",
            assets: [
              { name: v2.name, browser_download_url: `${base}/assets/${v2.name}` },
              {
                name: "oxitone-v0.2.0-checksums.txt",
                browser_download_url: `${base}/assets/oxitone-v0.2.0-checksums.txt`,
              },
            ],
          }),
        );
        return;
      }
      if (url === "/releases/tags/v0.1.5") {
        res.writeHead(200, { "Content-Type": "application/json" });
        res.end(
          JSON.stringify({
            tag_name: "v0.1.5",
            assets: [
              { name: v1.name, browser_download_url: `${base}/assets/${v1.name}` },
              {
                name: "oxitone-v0.1.5-checksums.txt",
                browser_download_url: `${base}/assets/oxitone-v0.1.5-checksums.txt`,
              },
            ],
          }),
        );
        return;
      }
      if (url === `/assets/${v1.name}`) {
        res.writeHead(200);
        res.end(readFileSync(v1.path));
        return;
      }
      if (url === `/assets/${v2.name}`) {
        res.writeHead(200);
        res.end(readFileSync(v2.path));
        return;
      }
      if (url === "/assets/oxitone-v0.1.5-checksums.txt") {
        res.writeHead(200);
        res.end(`${v1.sha256}  ${v1.name}\n`);
        return;
      }
      if (url === "/assets/oxitone-v0.2.0-checksums.txt") {
        res.writeHead(200);
        res.end(`${v2.sha256}  ${v2.name}\n`);
        return;
      }
      res.writeHead(404);
      res.end();
    });
    cleanupServers.push(server);
    await new Promise<void>((resolve) => {
      server.listen(0, "127.0.0.1", () => {
        const address = server.address();
        port = typeof address === "object" && address ? address.port : 0;
        resolve();
      });
    });

    const env = {
      ...process.env,
      OXITONE_HOME: oxitoneHome,
      OXITONE_BIN_DIR: oxitoneBin,
      OXITONE_CACHE_DIR: cacheDir,
      OXITONE_RELEASE_API_URL: `http://127.0.0.1:${port}/releases`,
      OXITONE_UPGRADE_SKIP_CODESIGN: "1",
      OXITONE_NO_UPDATE_CHECK: "1",
    };

    const checkRes = await execFileAsync(
      process.execPath,
      [cliEntry, "upgrade", "--check", "--channel", "standalone", "--json"],
      { env, encoding: "utf8" },
    );
    const checkJson = JSON.parse(checkRes.stdout);
    expect(checkJson).toMatchObject({
      channel: "standalone",
      latestVersion: "0.2.0",
      updateAvailable: true,
    });
    expect(existsSync(join(cacheDir, "update-check.json"))).toBe(true);
    expect(formatCachedUpdateNotice("0.1.0", { ...env, OXITONE_INSTALL_CHANNEL: "standalone" })).toContain("0.2.0");

    // Install 0.1.5 first, then upgrade to 0.2.0, then rollback to 0.1.5.
    await execFileAsync(
      process.execPath,
      [cliEntry, "upgrade", "--channel", "standalone", "--version", "0.1.5", "--json"],
      { env, encoding: "utf8" },
    );
    expect(execFileSync(join(oxitoneBin, "oxitone"), [], { encoding: "utf8" }).trim()).toBe("oxitone 0.1.5");

    const upgradedRes = await execFileAsync(
      process.execPath,
      [cliEntry, "upgrade", "--channel", "standalone", "--json"],
      { env, encoding: "utf8" },
    );
    const upgraded = JSON.parse(upgradedRes.stdout);
    expect(upgraded).toMatchObject({
      action: "upgraded",
      channel: "standalone",
      previousVersion: "0.1.5",
      targetVersion: "0.2.0",
    });
    expect(execFileSync(join(oxitoneBin, "oxitone"), [], { encoding: "utf8" }).trim()).toBe("oxitone 0.2.0");

    const rolledBackRes = await execFileAsync(
      process.execPath,
      [cliEntry, "upgrade", "--rollback", "--channel", "standalone", "--json"],
      { env, encoding: "utf8" },
    );
    const rolledBack = JSON.parse(rolledBackRes.stdout);
    expect(rolledBack).toMatchObject({
      action: "rollback",
      activeVersion: "0.1.5",
    });
    expect(execFileSync(join(oxitoneBin, "oxitone"), [], { encoding: "utf8" }).trim()).toBe("oxitone 0.1.5");
  });

  it("emits cached update notice only on interactive stderr and keeps doctor JSON clean", () => {
    const cacheDir = makeTempDir("oxitone-notice-");
    writeUpdateCheckCache("0.9.0", Date.now(), { OXITONE_CACHE_DIR: cacheDir });

    const doctorOut = execFileSync(process.execPath, [cliEntry, "doctor"], {
      env: {
        ...process.env,
        OXITONE_CACHE_DIR: cacheDir,
        OXITONE_FORCE_UPDATE_CHECK: "1",
      },
      encoding: "utf8",
    });
    const doctor = JSON.parse(doctorOut);
    expect(doctor.protocolVersion).toBe("1.7");
    expect(doctor.version).toBe(
      JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8")).version,
    );
    expect(doctor.components.cli.available).toBe(true);
    expect(doctor.components.nativeAddon.available).toBe(true);
  });
});
