import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, describe, expect, it } from "vitest";
import { createEngine, dispose, getPluginInfo, inspectOxpNative, registerOxp, renderWav } from "@oxitone/native";
import { oxpManifestSchema, oxpPluginSpecSchema, type OxpPluginSpec } from "@oxitone/protocol";
import {
  currentTargetId,
  discoverAllOxpPlugins,
  generatePluginDts,
  generateProjectPluginsDts,
  inspectOxp,
  matchesVersionRange,
  openOxp,
  openSolidOxp,
  packOxp,
  readOxpDeclarativeUi,
  readOxpTypes,
  resolveProjectOxpDependencies,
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

function sampleSpec(pluginId = "acme.gain", pluginVersion = "1.2.0"): OxpPluginSpec {
  return oxpPluginSpecSchema.parse({
    pluginId,
    pluginVersion,
    abiMajor: 3,
    abiMinor: 0,
    minHostVersion: "0.1.0",
    kind: "effect",
    inputLayout: "stereo",
    outputLayout: "stereo",
    sidechainInput: false,
    reportsTail: false,
    displayName: "Acme Gain",
    vendor: "Acme Audio",
    license: "MPL-2.0",
    parameters: [
      {
        id: "gain",
        label: "Gain",
        unit: "normalized",
        min: 0,
        max: 2,
        default: 1,
        smoothing: "none",
        rate: "audio",
        automation: true,
        mapping: "linear",
      },
    ],
  });
}

describe("OXP 1.0 custom binary container, bundle format, typegen & resolver", () => {
  it("packs, inspects, and verifies solid OXP1 (deflate & 4KB-aligned store) and unpacked bundles", async () => {
    const dir = await makeTemp("oxitone-oxp-sdk-");
    const target = currentTargetId();
    const binaryBytes = Buffer.from("OXP-TEST-BINARY-PAYLOAD-0123456789".repeat(32));
    const uiJson = {
      uiVersion: "1.0",
      title: "Acme Gain",
      size: { width: 480, height: 320 },
      pages: [
        {
          id: "main",
          title: "Main",
          groups: [
            {
              id: "g1",
              title: "Controls",
              columns: 1,
              controls: [{ kind: "knob", parameter: "gain", label: "Gain" }],
            },
          ],
        },
      ],
    };

    const solidPath = join(dir, "acme.gain.solid.oxp");
    const solidRes = await packOxp({
      outputPath: solidPath,
      format: "solid",
      compression: "deflate",
      plugin: sampleSpec(),
      targets: [{ target, bytes: binaryBytes }],
      ui: { declarative: uiJson },
      presets: [{ id: "warm", name: "Warm", data: { gain: 1.25 } }],
    });
    expect(solidRes.format).toBe("solid");
    expect(solidRes.oxpSha256).toMatch(/^[a-f0-9]{64}$/);

    const inspected = await inspectOxp(solidPath);
    expect(inspected.format).toBe("solid");
    expect(inspected.oxpSha256).toBe(solidRes.oxpSha256);
    expect(inspected.manifest.plugin.pluginId).toBe("acme.gain");
    expect((await verifyOxp(solidPath)).oxpSha256).toBe(solidRes.oxpSha256);

    const pkg = await openOxp(solidPath);
    expect(await readOxpDeclarativeUi(pkg)).toMatchObject({ title: "Acme Gain" });
    const dts = await readOxpTypes(pkg);
    expect(dts).toContain('"acme.gain"');
    expect(dts).toContain('"gain"?: number');

    // 4KB page-aligned store format check.
    const alignedPath = join(dir, "acme.gain.aligned.oxp");
    await packOxp({
      outputPath: alignedPath,
      format: "solid",
      compression: "store",
      align4k: true,
      plugin: sampleSpec(),
      targets: [{ target, bytes: binaryBytes }],
    });
    const alignedHandle = await openSolidOxp(alignedPath);
    const binEntry = alignedHandle.entries.find((e) => e.path.startsWith("binaries/"))!;
    expect(binEntry.dataOffset % 4096).toBe(0);

    // Tamper detection: flipping 1 byte inside solid archive must fail integrity verification.
    const tampered = Buffer.from(await readFile(solidPath));
    tampered[96] = tampered[96]! ^ 0xff;
    const tamperedPath = join(dir, "tampered.oxp");
    await writeFile(tamperedPath, tampered);
    await expect(verifyOxp(tamperedPath)).rejects.toThrow();

    // Unpacked directory bundle round-trip.
    const bundlePath = join(dir, "acme.gain.bundle.oxp");
    const bundleRes = await packOxp({
      outputPath: bundlePath,
      format: "bundle",
      plugin: sampleSpec(),
      targets: [{ target, bytes: binaryBytes }],
      ui: { declarative: uiJson },
    });
    expect(bundleRes.format).toBe("bundle");
    expect((await verifyOxp(bundlePath)).oxpSha256).toBe(bundleRes.oxpSha256);
    const bundlePkg = await openOxp(bundlePath);
    expect(await readOxpDeclarativeUi(bundlePkg)).toMatchObject({ title: "Acme Gain" });
  });

  it("resolves project-local and global OXP plugins with Node.js-style shadowing, semver, and hash locks", async () => {
    const dir = await makeTemp("oxitone-oxp-resolve-");
    const projectRoot = join(dir, "song");
    const globalDir = join(dir, "global-plugins");
    await mkdir(join(projectRoot, "plugins"), { recursive: true });
    await mkdir(globalDir, { recursive: true });
    const target = currentTargetId();

    const prevEnv = process.env.OXITONE_PLUGINS_DIR;
    process.env.OXITONE_PLUGINS_DIR = globalDir;
    cleanup.push(async () => {
      if (prevEnv === undefined) delete process.env.OXITONE_PLUGINS_DIR;
      else process.env.OXITONE_PLUGINS_DIR = prevEnv;
    });

    const projectGain = await packOxp({
      outputPath: join(projectRoot, "plugins/acme.gain.oxp"),
      format: "solid",
      plugin: sampleSpec("acme.gain", "1.3.0"),
      targets: [{ target, bytes: Buffer.from("project-gain-1.3.0") }],
    });
    const globalGain = await packOxp({
      outputPath: join(globalDir, "acme.gain.oxp"),
      format: "solid",
      plugin: sampleSpec("acme.gain", "1.1.0"),
      targets: [{ target, bytes: Buffer.from("global-gain-1.1.0") }],
    });
    const globalOnly = await packOxp({
      outputPath: join(globalDir, "acme.reverb.oxp"),
      format: "bundle",
      plugin: sampleSpec("acme.reverb", "2.0.0"),
      targets: [{ target, bytes: Buffer.from("global-reverb-2.0.0") }],
    });

    expect(matchesVersionRange("1.3.0", "^1.2.0")).toBe(true);
    expect(matchesVersionRange("2.0.0", "^1.2.0")).toBe(false);
    expect(matchesVersionRange("1.2.4", "~1.2.0")).toBe(true);

    const discovered = await discoverAllOxpPlugins(projectRoot);
    expect(discovered.filter((d) => d.manifest.plugin.pluginId === "acme.gain")).toHaveLength(2);

    const resolved = await resolveProjectOxpDependencies(projectRoot, {
      formatVersion: 1,
      entry: "song.ts",
      sourceRoots: ["."],
      exclude: [],
      plugins: {
        directories: [],
        dependencies: {
          // auto: project-local shadows global
          "acme.gain": { version: "^1.0.0", scope: "auto", sha256: projectGain.oxpSha256 },
          // global: resolves from global directory
          "acme.reverb": { version: "^2.0.0", scope: "global", sha256: globalOnly.oxpSha256 },
        },
      },
    });
    expect(resolved.find((r) => r.pluginId === "acme.gain")!.origin).toBe("project");
    expect(resolved.find((r) => r.pluginId === "acme.reverb")!.origin).toBe("global");

    // Explicit scope: "global" selects global version even though project-local exists.
    const explicitGlobal = await resolveProjectOxpDependencies(projectRoot, {
      formatVersion: 1,
      entry: "song.ts",
      sourceRoots: ["."],
      exclude: [],
      plugins: {
        directories: [],
        dependencies: {
          "acme.gain": { version: "^1.0.0", scope: "global", sha256: globalGain.oxpSha256 },
        },
      },
    });
    expect(explicitGlobal[0]!.origin).toBe("global");
    expect(explicitGlobal[0]!.pluginVersion).toBe("1.1.0");

    // Wrong SHA-256 lock fails closed.
    await expect(
      resolveProjectOxpDependencies(projectRoot, {
        formatVersion: 1,
        entry: "song.ts",
        sourceRoots: ["."],
        exclude: [],
        plugins: {
          directories: [],
          dependencies: {
            "acme.gain": { version: "^1.0.0", scope: "project", sha256: "f".repeat(64) },
          },
        },
      }),
    ).rejects.toThrow();

    // Project-level typegen produces a single module-augmentation declaration file.
    const spec = sampleSpec();
    const pluginDts = generatePluginDts(spec, spec.displayName);
    expect(pluginDts).toContain('declare module "@oxitone/core"');
    const projectDts = generateProjectPluginsDts([projectGain.manifest, globalOnly.manifest]);
    expect(projectDts).toContain('"acme.gain"');
    expect(projectDts).toContain('"acme.reverb"');
  });

  it("achieves exact binary and audio parity between TS packOxp() and Rust inspectOxpNative()/registerOxp()", async () => {
    const dir = await makeTemp("oxitone-oxp-parity-");
    const repo = fileURLToPath(new URL("../../../", import.meta.url));
    const fixtures = join(repo, "crates/render/tests/fixtures");
    const target = currentTargetId();
    const ext = process.platform === "darwin" ? "dylib" : process.platform === "win32" ? "dll" : "so";
    const gainLib = join(dir, `gain.${ext}`);
    await promisify(execFile)("cc", [
      "-std=c11",
      "-shared",
      "-fPIC",
      "-O2",
      "-I",
      join(repo, "include"),
      join(fixtures, "gain.c"),
      "-o",
      gainLib,
    ]);
    const gainManifest = JSON.parse(await readFile(join(fixtures, "gain.json"), "utf8"));
    const pluginSpec = oxpPluginSpecSchema.parse({
      ...gainManifest,
      displayName: "Fixture Gain",
      vendor: "Oxitone",
      license: "MPL-2.0",
    });

    const solidPath = join(dir, "fixture.gain.oxp");
    const bundlePath = join(dir, "fixture.gain.bundle.oxp");
    const tsSolid = await packOxp({
      outputPath: solidPath,
      format: "solid",
      compression: "deflate",
      plugin: pluginSpec,
      targets: [{ target, filePath: gainLib }],
    });
    const tsBundle = await packOxp({
      outputPath: bundlePath,
      format: "bundle",
      plugin: pluginSpec,
      targets: [{ target, filePath: gainLib }],
    });

    // Rust inspects the TS-packed solid archive and bundle and computes the exact same SHA-256!
    const rustSolid = inspectOxpNative(solidPath);
    const rustBundle = inspectOxpNative(bundlePath);
    expect(rustSolid.oxpSha256).toBe(tsSolid.oxpSha256);
    expect(rustSolid.format).toBe("solid");
    expect(oxpManifestSchema.parse(rustSolid.manifest).plugin.pluginId).toBe("fixture.gain");
    expect(rustBundle.oxpSha256).toBe(tsBundle.oxpSha256);
    expect(rustBundle.format).toBe("bundle");

    // Rust loads both TS-packed OXP artifacts via registerOxp() and renders identical WAVs!
    const snapshot = {
      protocolVersion: "1.0",
      revision: "1",
      id: "prj_cross_lang",
      sampleRate: 48_000,
      blockSize: 128,
      seed: 1,
      tempoMap: [{ startBeat: { numerator: 0, denominator: 1 }, bpm: 120 }],
      timeSignatureMap: [{ startBar: 1, numerator: 4, denominator: 4 }],
      markers: [],
      tracks: [
        {
          id: "trk_1",
          channelIds: ["chn_1"],
          patternClipIds: ["pcl_1"],
          sampleClipIds: [],
        },
      ],
      patterns: [
        {
          id: "pat_1",
          lengthBeats: { numerator: 2, denominator: 1 },
          notes: [
            {
              pitch: 60,
              start: { numerator: 0, denominator: 1 },
              duration: { numerator: 1, denominator: 1 },
              velocity: 0.8,
            },
          ],
        },
      ],
      patternClips: [
        {
          id: "pcl_1",
          patternId: "pat_1",
          trackId: "trk_1",
          startBeat: { numerator: 0, denominator: 1 },
          durationBeats: { numerator: 2, denominator: 1 },
        },
      ],
      sampleClips: [],
      samples: [],
      channels: [
        {
          id: "chn_1",
          instrument: { pluginId: "oxitone.wavetable", pluginVersion: "1.0.0", parameters: { level: 0.6 } },
          effectChain: [{ pluginId: "fixture.gain", pluginVersion: "1.0.0", parameters: { gain: 0.5 } }],
          level: 1,
          pan: 0,
          mixerChannelId: "mix_master",
        },
      ],
      mixerChannels: [],
      automation: [],
    };

    const renderWith = (oxpPath: string, expectedOxpHash: string, wavPath: string) => {
      const engine = createEngine({ allowPlugins: "any", audioBackend: "simulated" });
      try {
        const reg = registerOxp(engine, { path: oxpPath, expectedOxpHash });
        expect(reg.oxpSha256).toBe(expectedOxpHash);
        const info = getPluginInfo(engine, "fixture.gain", "1.0.0");
        expect(info.format).toBe("oxp");
        expect(info.abiMajor).toBe(3);
        const report = renderWav(engine, snapshot, { path: wavPath });
        expect(report.files[0]!.peakDbfs).toBeGreaterThan(-40);
      } finally {
        dispose(engine);
      }
    };

    const wavSolid = join(dir, "solid.wav");
    const wavBundle = join(dir, "bundle.wav");
    renderWith(solidPath, tsSolid.oxpSha256, wavSolid);
    renderWith(bundlePath, tsBundle.oxpSha256, wavBundle);
    expect((await readFile(wavSolid)).equals(await readFile(wavBundle))).toBe(true);
  });
});
