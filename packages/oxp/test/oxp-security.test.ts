import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ErrorCode, OxitoneError, oxpPluginSpecSchema, type OxpPluginSpec } from "@oxitone/protocol";
import {
  crc32,
  currentTargetId,
  generateProjectPluginsDts,
  matchesVersionRange,
  openOxp,
  packOxp,
  resolveProjectOxpDependencies,
  sha256Bytes,
  validateEntryPath,
  verifyOxp,
} from "../src/index.js";

const cleanup: (() => Promise<void>)[] = [];
afterEach(async () => {
  for (const fn of cleanup.splice(0).reverse()) await fn();
});

async function makeTemp(prefix: string): Promise<string> {
  const dir = await mkdtemp(join(tmpdir(), prefix));
  cleanup.push(() => rm(dir, { recursive: true, force: true }));
  return dir;
}

function sampleSpec(pluginId = "acme.sec", pluginVersion = "1.0.0"): OxpPluginSpec {
  return oxpPluginSpecSchema.parse({
    pluginId,
    pluginVersion,
    abiMajor: 1,
    abiMinor: 0,
    minHostVersion: "0.1.0",
    kind: "effect",
    inputLayout: "stereo",
    outputLayout: "stereo",
    sidechainInput: false,
    reportsTail: false,
    displayName: "Security Test FX",
    vendor: "Acme Audio",
    parameters: [],
  });
}

describe("OXP 1.0 security hardening, semver, containment & typegen deduplication", () => {
  it("enforces SemVer 2.0.0 prerelease gating, compound ranges, and rejects malformed ranges", async () => {
    expect(matchesVersionRange("1.0.0-alpha.1", "^1.0.0")).toBe(false);
    expect(matchesVersionRange("1.0.0-alpha.1", "*")).toBe(false);
    expect(matchesVersionRange("1.0.0-alpha.2", ">=1.0.0-alpha.1")).toBe(true);
    expect(matchesVersionRange("2.0.0-alpha.1", ">=1.0.0-alpha.1")).toBe(false);
    expect(matchesVersionRange("1.5.0", ">=1.0.0 <2.0.0")).toBe(true);
    expect(matchesVersionRange("2.0.0", ">=1.0.0 <2.0.0")).toBe(false);
    expect(matchesVersionRange("1.5.0", ">=1.0.0, <=1.5.0")).toBe(true);

    const dir = await makeTemp("oxitone-oxp-semver-");
    await expect(
      resolveProjectOxpDependencies(dir, {
        formatVersion: 1,
        entry: "song.ts",
        plugins: {
          dependencies: {
            "acme.sec": { version: "not-a-semver" },
          },
        },
      }),
    ).rejects.toMatchObject({ code: ErrorCode.InvalidProject });
  });

  it("rejects path-traversal pluginIds, colons in entry paths, projectRoot escapes, and resolveGlobal bypass", async () => {
    expect(() =>
      oxpPluginSpecSchema.parse({
        ...sampleSpec(),
        pluginId: "../../evil",
      }),
    ).toThrow();
    expect(() => validateEntryPath("C:evil.dll")).toThrow();
    expect(() => validateEntryPath("bin/foo:bar")).toThrow();

    const dir = await makeTemp("oxitone-oxp-contain-");
    const projectRoot = join(dir, "proj");
    const globalDir = join(dir, "global");
    await mkdir(join(projectRoot, "plugins"), { recursive: true });
    await mkdir(globalDir, { recursive: true });

    const prevEnv = process.env.OXITONE_PLUGINS_DIR;
    process.env.OXITONE_PLUGINS_DIR = globalDir;
    cleanup.push(async () => {
      if (prevEnv === undefined) delete process.env.OXITONE_PLUGINS_DIR;
      else process.env.OXITONE_PLUGINS_DIR = prevEnv;
    });

    await packOxp({
      outputPath: join(globalDir, "acme.sec.oxp"),
      format: "solid",
      plugin: sampleSpec("acme.sec", "1.0.0"),
      targets: [{ target: currentTargetId(), bytes: Buffer.from("global-only") }],
    });

    // resolveGlobal: false must block scope: "global".
    await expect(
      resolveProjectOxpDependencies(projectRoot, {
        formatVersion: 1,
        entry: "song.ts",
        plugins: {
          resolveGlobal: false,
          dependencies: { "acme.sec": { version: "^1.0.0", scope: "global" } },
        },
      }),
    ).rejects.toMatchObject({ code: ErrorCode.AssetUnavailable });

    // dep.path escaping projectRoot must fail with InvalidProject.
    await expect(
      resolveProjectOxpDependencies(projectRoot, {
        formatVersion: 1,
        entry: "song.ts",
        plugins: {
          dependencies: { "acme.sec": { version: "^1.0.0", scope: "project", path: "../global/acme.sec.oxp" } },
        },
      }),
    ).rejects.toMatchObject({ code: ErrorCode.InvalidProject });

    // scope: "global" cannot combine with dep.path.
    await expect(
      resolveProjectOxpDependencies(projectRoot, {
        formatVersion: 1,
        entry: "song.ts",
        plugins: {
          dependencies: { "acme.sec": { version: "^1.0.0", scope: "global", path: "plugins/acme.sec.oxp" } },
        },
      }),
    ).rejects.toMatchObject({ code: ErrorCode.InvalidProject });
  });

  it("rejects TS deflate bombs, bundle symlinks, and live on-disk bundle mutations", async () => {
    const dir = await makeTemp("oxitone-oxp-bomb-");
    const target = currentTargetId();

    // 1. Deflate bomb: deflate stream expands to 128 KiB while TOC claims uncompressedSize = 16.
    const solidPath = join(dir, "bomb.oxp");
    await packOxp({
      outputPath: solidPath,
      format: "solid",
      compression: "deflate",
      plugin: sampleSpec("acme.bomb", "1.0.0"),
      targets: [{ target, bytes: Buffer.alloc(128 * 1024, 0) }],
    });
    const bytes = Buffer.from(await readFile(solidPath));
    const tocOffset = Number(bytes.readBigUInt64LE(32));
    const footerOffset = bytes.length - 44;
    const entry1 = tocOffset + 64 + Buffer.byteLength("oxp.json", "utf8");
    bytes.writeBigUInt64LE(16n, entry1 + 24);
    bytes.writeUInt32LE(crc32(bytes.subarray(tocOffset, footerOffset)), footerOffset + 32);
    sha256Bytes(bytes.subarray(0, footerOffset)).copy(bytes, footerOffset);
    const tamperedPath = join(dir, "bomb-tampered.oxp");
    await writeFile(tamperedPath, bytes);

    try {
      await verifyOxp(tamperedPath);
      expect.unreachable("deflate bomb should have failed verification");
    } catch (err) {
      expect(OxitoneError.isOxitoneError(err)).toBe(true);
    }

    // 2. Bundle live tamper detection and symlink rejection.
    const bundlePath = join(dir, "acme.sym.oxp");
    await packOxp({
      outputPath: bundlePath,
      format: "bundle",
      plugin: sampleSpec("acme.sym", "1.0.0"),
      targets: [{ target, bytes: Buffer.from("bundle-binary") }],
    });
    const handle = await openOxp(bundlePath);
    await handle.verify();
    await writeFile(join(bundlePath, "extra.bin"), "mutated");
    await expect(handle.verify()).rejects.toThrow();
    await rm(join(bundlePath, "extra.bin"));

    if (process.platform !== "win32") {
      await symlink(join(bundlePath, "oxp.json"), join(bundlePath, "escape.json"));
      await expect(openOxp(bundlePath)).rejects.toThrow();
    }
  });

  it("emits one plain entry and one entry per version in generateProjectPluginsDts", async () => {
    const dir = await makeTemp("oxitone-oxp-dts-");
    const target = currentTargetId();
    const v1 = await packOxp({
      outputPath: join(dir, "v1.oxp"),
      format: "solid",
      plugin: sampleSpec("acme.dup", "1.0.0"),
      targets: [{ target, bytes: Buffer.from("v1") }],
    });
    const v2 = await packOxp({
      outputPath: join(dir, "v2.oxp"),
      format: "solid",
      plugin: sampleSpec("acme.dup", "2.0.0"),
      targets: [{ target, bytes: Buffer.from("v2") }],
    });
    const dts = generateProjectPluginsDts([v1.manifest, v2.manifest]);
    expect(dts.match(/"acme\.dup":/g)).toHaveLength(1);
    expect(dts.match(/"acme\.dup@2\.0\.0":/g)).toHaveLength(1);
    expect(dts.match(/version: "1\.0\.0"/g)).toHaveLength(1);
    expect(generateProjectPluginsDts([v1.manifest, v1.manifest])).not.toContain('"2.0.0"');
  });
});
