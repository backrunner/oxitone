import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
  ErrorCode,
  sourceProjectConfigSchema,
  type ProjectPluginDeclaration,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import {
  currentTargetId,
  declaredDependencies,
  dependencyFor,
  generateProjectPluginsDts,
  packOxp,
  pluginReferences,
  resolveProjectOxp,
  resolveProjectOxpDependencies,
  withDependency,
} from "../src/index.js";

const id = "acme.pad";
let root: string;

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "oxp-versions-"));
  await mkdir(join(root, "plugins"));
});
afterEach(async () => rm(root, { recursive: true, force: true }));

function pack(version: string, parameter = "tone", file = version) {
  return packOxp({
    outputPath: join(root, "plugins", file + ".oxp"),
    plugin: {
      pluginId: id,
      pluginVersion: version,
      displayName: "Pad",
      vendor: "Acme",
      kind: "effect",
      abiMajor: 1,
      abiMinor: 0,
      minHostVersion: "0.1.0",
      sidechainInput: false,
      reportsTail: false,
      inputLayout: "stereo",
      outputLayout: "stereo",
      parameters: [
        {
          id: parameter,
          label: parameter,
          unit: "normalized",
          min: 0,
          max: 1,
          default: 0,
          smoothing: "none",
          rate: "audio",
          automation: true,
          mapping: "linear",
        },
      ],
    },
    targets: [{ target: currentTargetId(), bytes: Buffer.from(`Never executable: ${version} ${parameter}`) }],
  });
}

const config = (declaration?: ProjectPluginDeclaration): SourceProjectConfig =>
  sourceProjectConfigSchema.parse({
    formatVersion: 1,
    entry: "song.ts",
    plugins: { resolveGlobal: false, ...(declaration ? { dependencies: { [id]: declaration } } : {}) },
  });
const uses = (...versions: string[]) => versions.map((pluginVersion) => ({ pluginId: id, pluginVersion }));
const versions = async (declaration: ProjectPluginDeclaration, ...used: string[]) =>
  (await resolveProjectOxpDependencies(root, config(declaration), undefined, uses(...used))).map(
    (dep) => dep.pluginVersion,
  );

describe("resolving several versions of one plugin", () => {
  it("resolves every lock and every used version inside an open range", async () => {
    const first = await pack("1.0.0");
    await pack("1.2.0");
    await pack("2.0.0");
    const lock = { version: "^1.0.0", sha256: first.oxpSha256 };
    expect(await versions([lock, { version: "^2.0.0" }])).toEqual(["1.0.0", "2.0.0"]);
    expect(await versions({ version: "^1.0.0" }, "1.0.0", "1.2.0")).toEqual(["1.0.0", "1.2.0"]);
    // The lock already covers 1.0.0, so the range only adds what is missing.
    expect(await versions([{ version: "^1.0.0" }, lock], "1.0.0", "1.2.0")).toEqual(["1.0.0", "1.2.0"]);
    expect(await versions({ version: "^1.0.0" })).toEqual(["1.2.0"]);
    await expect(versions({ version: "^1.0.0" }, "1.1.0")).rejects.toMatchObject({ code: ErrorCode.AssetUnavailable });
  });

  it("refuses two builds of the same version", async () => {
    const first = await pack("1.0.0");
    const rebuilt = await pack("1.0.0", "colour", "rebuilt");
    await expect(
      versions([
        { version: "^1.0.0", sha256: first.oxpSha256 },
        { version: "1.0.0", sha256: rebuilt.oxpSha256 },
      ]),
    ).rejects.toMatchObject({ code: ErrorCode.PluginManifestMismatch });
    expect(() => config([])).toThrow();
  });

  it("registers the versions used by a snapshot for standalone scripts", async () => {
    await pack("1.0.0");
    await pack("1.2.0");
    await writeFile(join(root, "oxitone.json"), JSON.stringify(config({ version: "^1.0.0" })));
    const snapshot = {
      channels: [{ instrument: { pluginId: "oxitone.noise", pluginVersion: "1.0.0" }, effectChain: uses("1.0.0") }],
      mixerChannels: [{ inserts: uses("1.2.0", "1.0.0") }],
    };
    expect(pluginReferences(snapshot)).toHaveLength(3);
    const resolved = await resolveProjectOxp(root, undefined, pluginReferences(snapshot));
    expect(resolved.registerOptions).toHaveLength(2);
  });
});

describe("locking versions", () => {
  const lock = (version: string, digit: string) => ({ version: `^${version}`, sha256: digit.repeat(64) });
  const plugin = (pluginVersion: string) => ({ pluginId: id, pluginVersion });

  it("adds a version next to the others and replaces the lock of the same version", () => {
    const one = withDependency(config(), plugin("1.0.0"), lock("1.0.0", "a"));
    expect(one.plugins?.dependencies?.[id]).toEqual(lock("1.0.0", "a"));
    const two = withDependency(one, plugin("1.2.0"), lock("1.2.0", "b"));
    expect(declaredDependencies(two, id)).toEqual([lock("1.0.0", "a"), lock("1.2.0", "b")]);
    const rebuilt = withDependency(two, plugin("1.0.0"), lock("1.0.0", "c"));
    expect(declaredDependencies(rebuilt, id)).toEqual([lock("1.2.0", "b"), lock("1.0.0", "c")]);
    expect(dependencyFor(rebuilt, plugin("1.0.0"))).toEqual(lock("1.0.0", "c"));
    expect(dependencyFor(rebuilt, plugin("1.2.0"))).toEqual(lock("1.2.0", "b"));
    expect(declaredDependencies(config(), id)).toEqual([]);
  });

  it("drops a lock only when its last use is replaced", () => {
    const both = config([lock("1.0.0", "a"), lock("2.0.0", "b")]);
    const next = lock("3.0.0", "c");
    const before = uses("1.0.0", "2.0.0");
    const still = withDependency(both, plugin("3.0.0"), next, { before, after: uses("1.0.0", "2.0.0", "3.0.0") });
    expect(declaredDependencies(still, id)).toHaveLength(3);
    const gone = withDependency(both, plugin("3.0.0"), next, { before, after: uses("2.0.0", "3.0.0") });
    expect(declaredDependencies(gone, id)).toEqual([lock("2.0.0", "b"), next]);
  });

  it("keeps an open range while another version relies on it", () => {
    const open = config({ version: "^1.0.0" });
    const next = lock("1.2.0", "b");
    const kept = withDependency(open, plugin("1.2.0"), next, { before: uses("1.0.0"), after: uses("1.0.0", "1.2.0") });
    expect(declaredDependencies(kept, id)).toEqual([{ version: "^1.0.0" }, next]);
    const replaced = withDependency(open, plugin("1.2.0"), next, { before: [], after: uses("1.2.0") });
    expect(replaced.plugins?.dependencies?.[id]).toEqual(next);
  });
});

it("types each version separately, with the default version under the plain ID", async () => {
  const two = await pack("2.0.0", "colour");
  const one = await pack("1.0.0");
  const dts = generateProjectPluginsDts([two.manifest, one.manifest]);
  expect(dts).toContain('"acme.pad@1.0.0": OxitonePluginTypes["acme.pad"];');
  const [plain, versioned] = dts.split('"acme.pad@2.0.0": {');
  expect(plain).toContain('"tone"?: number');
  expect(plain).not.toContain('"colour"');
  expect(versioned).toContain('"colour"?: number');
});
