import { generateKeyPairSync, sign } from "node:crypto";
import { mkdtemp, readFile, readdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createEngine, dispose, inspectOxpNative, registerOxp } from "@oxitone/native";
import {
  ErrorCode,
  oxpPluginSpecSchema,
  supportsPluginHost,
  type OxpPluginSpec,
  type OxpTargetId,
} from "@oxitone/protocol";
import {
  createOxpRegistry,
  currentTargetId,
  inspectOxp,
  manageOxpUpdates,
  OXP_HOST_VERSION,
  packOxp,
  parseOxpRegistry,
  readOxpRegistry,
  resolveOxpDependency,
  resolveProjectOxpDependencies,
  scanOxpPlugins,
} from "../src/index.js";

let root: string;
let project: string;
let installed: string;
let feed: string;
const id = "test.instrument";
const target = currentTargetId();
const source = () => ({ registry: join(feed, "registry.json") });
const apply = () => manageOxpUpdates({ mode: "apply", projectRoot: project, source: source() });
const manifest: OxpPluginSpec = {
  pluginId: id,
  pluginVersion: "1.0.0",
  minHostVersion: "0.1.0",
  displayName: "Test",
  vendor: "Acme",
  abiMajor: 1,
  abiMinor: 0,
  kind: "instrument",
  inputLayout: "none",
  outputLayout: "stereo",
  parameters: [],
  sidechainInput: false,
  reportsTail: false,
};

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "oxp-registry-"));
  project = join(root, "project");
  installed = join(project, "plugins");
  feed = join(root, "feed");
});
afterEach(async () => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  await rm(root, { recursive: true, force: true });
});

function pack(
  directory: string,
  version: string,
  overrides: Partial<OxpPluginSpec> = {},
  platform: OxpTargetId = target,
) {
  return packOxp({
    outputPath: join(directory, version + ".oxp"),
    plugin: { ...manifest, pluginVersion: version, ...overrides },
    targets: [{ target: platform, bytes: Buffer.from("Never executable: " + version) }],
  });
}

async function publish(...versions: string[]) {
  const registry = await createOxpRegistry(versions.map((v) => join(feed, v + ".oxp")));
  await writeFile(source().registry, JSON.stringify(registry));
  return registry;
}

describe("host interval parity, scans and resolution", () => {
  it("discovers a project’s extra folders and honors global opt-out without a second config argument", async () => {
    await pack(join(project, "extra"), "1.0.0");
    await pack(join(project, "elsewhere"), "1.1.0");
    vi.stubEnv("OXITONE_PLUGINS_DIR", join(project, "elsewhere"));
    await writeFile(
      join(project, "oxitone.json"),
      JSON.stringify({
        formatVersion: 1,
        entry: "src/song.ts",
        plugins: { directories: ["extra"], resolveGlobal: false, dependencies: { [id]: { version: "^1.0.0" } } },
      }),
    );
    const inventory = await scanOxpPlugins(project);
    expect(inventory.plugins.map((p) => p.origin)).toEqual(["project"]);
    expect((await resolveProjectOxpDependencies(project))[0]?.pluginVersion).toBe("1.0.0");
  });
  it("compares the release separately from ABI, rejects empty intervals and blocks explicit registration", async () => {
    const req = { minHostVersion: "0.1.0", maxHostVersionExclusive: OXP_HOST_VERSION };
    expect(supportsPluginHost(req, "0.1.0+local")).toBe(true);
    expect(supportsPluginHost(req, OXP_HOST_VERSION)).toBe(false);
    expect(oxpPluginSpecSchema.safeParse({ ...manifest, maxHostVersionExclusive: "0.1.0+build" }).success).toBe(false);
    const blocked = await pack(installed, "1.5.0", req);
    expect(inspectOxpNative(blocked.outputPath)).toMatchObject({ manifest: { plugin: req } });
    const engine = createEngine({ audioBackend: "simulated", allowPlugins: "any" });
    try {
      expect(() => registerOxp(engine, { path: blocked.outputPath })).toThrow(
        expect.objectContaining({ code: ErrorCode.PluginAbiMismatch }),
      );
    } finally {
      dispose(engine);
    }
    await expect(
      resolveOxpDependency(id, { scope: "project", version: "*", path: "plugins/1.5.0.oxp" }, project),
    ).rejects.toMatchObject({ code: ErrorCode.PluginAbiMismatch });
  });

  it("filters by host, target and pins before ranking, and reports bad files without following links", async () => {
    const old = await pack(installed, "1.0.0");
    await pack(installed, "1.1.0");
    await pack(installed, "1.2.0", { minHostVersion: "90.0.0" });
    await pack(installed, "1.3.0", {}, "wasm32-oxp");
    await writeFile(join(installed, "invalid.oxp"), "oops");
    await symlink(old.outputPath, join(installed, "linked.oxp"));
    const scan = await scanOxpPlugins(project, undefined, "project");
    expect(scan.plugins).toHaveLength(4);
    expect(scan.issues).toHaveLength(2);
    const dep = { scope: "project", version: "^1.0.0" } as const;
    expect((await resolveOxpDependency(id, dep, project)).pluginVersion).toBe("1.1.0");
    for (const lock of [
      { sha256: old.oxpSha256 },
      { targets: { [target]: { sha256: old.manifest.targets[target]!.sha256 } } },
    ]) {
      expect((await resolveOxpDependency(id, { ...dep, ...lock }, project)).registerOptions.expectedOxpHash).toBe(
        old.oxpSha256,
      );
    }
  });
});

describe("verified side-by-side updates", () => {
  it("keeps local results offline and does not backfill retained copies or install missing IDs", async () => {
    await pack(installed, "1.0.0");
    await pack(installed, "1.5.0");
    await pack(feed, "1.3.0");
    await pack(feed, "2.1.0", { pluginId: "demo.missing" });
    await publish("1.3.0", "2.1.0");
    const scan = () => manageOxpUpdates({ mode: "scan", projectRoot: project, source: source() });
    expect((await scan()).registryOnly).toContainEqual({ pluginId: "demo.missing", pluginVersion: "2.1.0" });
    const report = await apply();
    expect(report.plugins[0]?.update).toMatchObject({ status: "installed", installedVersion: "1.5.0" });
    expect(await readdir(installed)).toHaveLength(2);
    await rm(source().registry);
    const offline = await scan();
    expect(offline.registryError).toMatch(/registry/i);
    expect(offline.plugins.filter((p) => p.origin === "project")).toHaveLength(2);
    await expect(apply()).rejects.toMatchObject({ code: ErrorCode.AssetUnavailable });
  });

  it("takes the highest compatible stable SemVer within the installed major and project range, even under contention", async () => {
    const old = await pack(installed, "1.0.0");
    await pack(feed, "1.0.2");
    await pack(feed, "1.1.0");
    await pack(feed, "1.2.0", { vendor: "Other" });
    await pack(feed, "1.3.0", { minHostVersion: "99.0.0" });
    await pack(feed, "1.4.0", {}, "wasm32-oxp");
    await pack(feed, "1.5.0-beta.1");
    await pack(feed, "2.0.0");
    await publish("1.0.2", "1.1.0", "1.2.0", "1.3.0", "1.4.0", "1.5.0-beta.1", "2.0.0");
    const check = await manageOxpUpdates({ mode: "check", projectRoot: project, source: source() });
    expect(check.plugins[0]?.update).toMatchObject({
      status: "available",
      latest: "2.0.0",
      release: { pluginVersion: "1.1.0" },
    });
    expect(await readdir(installed)).toEqual(["1.0.0.oxp"]);
    await writeFile(
      join(project, "oxitone.json"),
      JSON.stringify({
        formatVersion: 1,
        entry: "song.ts",
        plugins: { dependencies: { [id]: { version: "~1.0.0" } } },
      }),
    );
    const reports = await Promise.all([apply(), apply()]);
    for (const report of reports) expect(report.issues).toEqual([]);
    const result = join(installed, id + "@1.0.2.oxp");
    expect((await inspectOxp(result)).manifest.plugin.pluginVersion).toBe("1.0.2");
    expect((await inspectOxp(old.outputPath)).oxpSha256).toBe(old.oxpSha256);
    expect((await apply()).plugins.every((p) => !p.installedPath)).toBe(true);
    expect(await readdir(installed)).toHaveLength(2);
  });

  it("preserves every project pin, handles incompatible registries and blocks ambiguous or non-sibling artifacts", async () => {
    const old = await pack(installed, "1.0.0");
    await pack(feed, "1.1.0");
    const registry = await publish("1.1.0");
    for (const pin of [
      { path: "plugins/1.0.0.oxp" },
      { sha256: old.oxpSha256 },
      { targets: { [target]: { sha256: old.manifest.targets[target]!.sha256 } } },
    ]) {
      const text = JSON.stringify({
        formatVersion: 1,
        entry: "song.ts",
        plugins: { dependencies: { [id]: { version: "^1.0.0", ...pin } } },
      });
      const path = join(project, "oxitone.json");
      await writeFile(path, text);
      expect((await apply()).plugins[0]?.update?.status).toBe("locked");
      expect(await readFile(path, "utf8")).toBe(text);
    }
    expect(await readdir(installed)).toHaveLength(1);
    expect(() => parseOxpRegistry({ ...registry, formatVersion: 2 })).toThrow(/unsupported/i);
    expect(() => parseOxpRegistry({ ...registry, releases: registry.releases.concat(registry.releases) })).toThrow(
      /ambiguous/,
    );
    for (const file of ["../evil.oxp", "//other/evil.oxp", "https://other/exe.oxp"]) {
      expect(() => parseOxpRegistry({ ...registry, releases: [{ ...registry.releases[0], file }] })).toThrow();
    }
  });

  it("never publishes mismatched package, identity or binary hashes, truncation or an existing conflicting file", async () => {
    const old = await pack(installed, "1.0.0");
    const pkg = await pack(feed, "1.1.0");
    const registry = await publish("1.1.0");
    for (const patch of [
      { oxpSha256: "f".repeat(64) },
      { pluginVersion: "1.1.1" },
      { targets: { [target]: "e".repeat(64) } },
    ]) {
      await writeFile(
        source().registry,
        JSON.stringify({ ...registry, releases: [{ ...registry.releases[0], ...patch }] }),
      );
      expect((await apply()).issues).toHaveLength(1);
      expect(await readdir(installed)).toEqual(["1.0.0.oxp"]);
    }
    await publish("1.1.0");
    const dest = join(installed, id + "@1.1.0.oxp");
    await writeFile(dest, "existing");
    expect((await apply()).issues.some((i) => i.code === ErrorCode.PluginTaskConflict)).toBe(true);
    expect(await readFile(dest, "utf8")).toBe("existing");
    await rm(dest);
    await writeFile(pkg.outputPath, "bad");
    expect((await apply()).issues).toHaveLength(1);
    expect(await readdir(installed)).toEqual(["1.0.0.oxp"]);
    expect((await inspectOxp(old.outputPath)).oxpSha256).toBe(old.oxpSha256);
  });

  it("requires a pinned key for HTTPS and verifies the signature on the exact bytes before use", async () => {
    const pkg = await pack(feed, "1.1.0");
    const data = await publish("1.1.0");
    const raw = await readFile(source().registry);
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const remote = { registry: "https://plugins.example.invalid/oxp/registry.json", publicKey: join(root, "key.pem") };
    await writeFile(remote.publicKey, publicKey.export({ type: "spki", format: "pem" }));
    const signature = sign(null, raw, privateKey);
    const fetchMock = vi.fn(async (url: string, init: RequestInit) => {
      expect(init.redirect).toBe("error");
      if (url === remote.registry) return new Response(raw);
      if (url === remote.registry + ".sig") return new Response(signature);
      if (url === "https://plugins.example.invalid/oxp/1.1.0.oxp") return new Response(await readFile(pkg.outputPath));
      throw new Error(url);
    });
    vi.stubGlobal("fetch", fetchMock);
    await expect(readOxpRegistry({ registry: remote.registry })).rejects.toThrow(/public-key/);
    await expect(readOxpRegistry({ ...remote, registry: "http://example.invalid/a" })).rejects.toThrow();
    expect(fetchMock).not.toHaveBeenCalled();
    expect(await readOxpRegistry(remote)).toEqual(data);
    await pack(installed, "1.0.0");
    const result = await manageOxpUpdates({ mode: "apply", source: remote, projectRoot: project });
    expect(result.issues).toEqual([]);
    expect(result.plugins[0]?.installedPath).toBeDefined();
    signature.fill(0);
    await expect(readOxpRegistry(remote)).rejects.toThrow(/signature/);
  });
});
