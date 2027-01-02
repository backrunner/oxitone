import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { currentTargetId, packOxp } from "@oxitone/oxp";
import { ErrorCode, type DocumentView } from "@oxitone/protocol";
import { runOxpCommand } from "../../src/oxp.js";
import { dueSettings, maintainOxpLibrary } from "../../src/oxp/maintenance.js";
import { cachePath, catalogRegistry, readSettings, settingsPath } from "../../src/oxp/settings.js";
import { profiles } from "../../src/oxp/sources.js";
import { DawRunner } from "../../src/preview/daw-runner.js";
import { discoverOxpCatalogPlugins, resolveManifestOxpPlugins } from "../../src/source/plugins/oxp-discovery.js";

let root: string;
let globalDir: string;
let feed: string;
let project: string;
const id = "demo.updates";
const hour = 3600_000;

function pack(directory: string, version: string, minHostVersion = "0.1.0") {
  return packOxp({
    outputPath: join(directory, version + ".oxp"),
    plugin: {
      pluginId: id,
      pluginVersion: version,
      displayName: "Gain",
      vendor: "Test",
      kind: "effect",
      abiMajor: 1,
      abiMinor: 0,
      minHostVersion,
      parameters: [],
      sidechainInput: false,
      reportsTail: false,
      inputLayout: "stereo",
      outputLayout: "stereo",
    },
    targets: [{ target: currentTargetId(), bytes: Buffer.from("Not executable: " + version) }],
  });
}

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "oxp-maintenance-"));
  globalDir = join(root, "global");
  project = join(root, "project");
  feed = join(root, "releases");
  await mkdir(project);
  vi.stubEnv("OXITONE_PLUGINS_DIR", globalDir);
  vi.stubEnv("OXITONE_OXP_CONFIG", join(root, "settings.json"));
  vi.stubEnv("OXITONE_CACHE_DIR", join(root, "cache"));
  vi.stubEnv("CI", undefined);
  vi.stubEnv("OXITONE_NO_UPDATE_CHECK", undefined);
  await pack(globalDir, "1.0.0");
  await pack(feed, "1.2.0");
  await pack(feed, "1.3.0", "99.0.0");
  await runOxpCommand(["registry", feed]);
});

afterEach(async () => {
  vi.unstubAllEnvs();
  await rm(root, { recursive: true, force: true });
});

it("honors user policy, caches the last good feed across failures and retries without triggering any automatic project edits", async () => {
  const now = Date.now();
  expect(await dueSettings(now)).toBeUndefined();
  await runOxpCommand(["configure", "--registry", join(feed, "registry.json")]);
  await maintainOxpLibrary(now);
  expect(await readdir(globalDir)).toEqual(["1.0.0.oxp"]);
  expect(await dueSettings(now + 23 * hour)).toBeUndefined();
  expect((await dueSettings(now + 24 * hour))?.mode).toBe("check");
  const catalog = await discoverOxpCatalogPlugins(project);
  expect(catalog.plugins.find((p) => p.entry.pluginId === id)?.entry.registryStatus).toEqual({
    status: "available",
    version: "1.2.0",
    cached: false,
  });
  await writeFile(join(feed, "registry.json"), "invalid");
  await maintainOxpLibrary(now + 24 * hour);
  expect((await catalogRegistry())?.failed).toBe(true);
  expect((await catalogRegistry())?.registry?.releases).toHaveLength(2);
  expect(await dueSettings(now + 24 * hour + 60_000)).toBeUndefined();
  expect(await dueSettings(now + 25 * hour)).toBeDefined();
  await expect(runOxpCommand(["registry", feed])).rejects.toThrow();
  await rm(join(feed, "registry.json"));
  await runOxpCommand(["registry", feed]);
  await runOxpCommand(["configure", "--mode", "apply"]);
  vi.stubEnv("OXITONE_NO_UPDATE_CHECK", "1");
  await maintainOxpLibrary(now);
  vi.stubEnv("OXITONE_NO_UPDATE_CHECK", undefined);
  vi.stubEnv("CI", "true");
  expect(await dueSettings(now)).toBeUndefined();
  vi.stubEnv("CI", undefined);
  expect(await readdir(globalDir)).toHaveLength(1);
  await Promise.all([maintainOxpLibrary(now), maintainOxpLibrary(now)]);
  expect((await readdir(globalDir)).sort()).toEqual(["1.0.0.oxp", id + "@1.2.0.oxp"]);
  await runOxpCommand(["configure", "--mode", "off"]);
  expect(await dueSettings(now + 28 * hour)).toBeUndefined();
  expect(await readdir(project)).toEqual([]);
});

it("supports a manual dry run, protects exact authored references, and keeps unsupported packages out of native verification", async () => {
  const local = join(project, "plugins");
  const pinned = await pack(local, "1.0.0");
  const bad = await pack(local, "1.5.0", "99.0.0");
  await writeFile(join(local, "broken.oxp"), "bad");
  const registry = join(feed, "registry.json");
  const manifest = JSON.stringify({
    formatVersion: 1,
    entry: "song.ts",
    plugins: { resolveGlobal: false, dependencies: { [id]: { version: "^1.0.0" } } },
  });
  await writeFile(join(project, "oxitone.json"), manifest);
  const entries = await discoverOxpCatalogPlugins(project);
  expect(entries.plugins.find((p) => p.entry.pluginVersion === "1.5.0")).toMatchObject({
    entry: { availability: "unsupported", hostRange: ">=99.0.0" },
  });
  expect(entries.plugins.some((p) => p.entry.availability === "invalid")).toBe(true);
  await expect(runOxpCommand(["install", bad.outputPath, "--project", project])).rejects.toMatchObject({
    code: ErrorCode.PluginAbiMismatch,
  });
  await rm(join(local, "broken.oxp"));
  const args = ["update", id, "--project", project, "--registry", registry];
  await runOxpCommand([...args, "--check"]);
  expect(await readdir(local)).toHaveLength(2);
  await runOxpCommand(args);
  expect(await readdir(local)).toHaveLength(3);
  const snapshot = { channels: [], mixerChannels: [{ inserts: [{ pluginId: id, pluginVersion: "1.0.0" }] }] };
  const original = await resolveManifestOxpPlugins(project, undefined, snapshot);
  expect(original.oxpPlugins[0]?.path).toBe(join(local, "1.0.0.oxp"));
  expect((await resolveManifestOxpPlugins(project)).oxpPlugins[0]?.path).toBe(join(local, id + "@1.2.0.oxp"));
  expect(await readFile(join(project, "oxitone.json"), "utf8")).toBe(manifest);
  await runOxpCommand(["typegen", "--project", project]);
  expect(await readFile(join(project, ".oxitone/plugins.d.ts"), "utf8")).toContain('version: "1.2.0"');
  const locked = JSON.parse(manifest);
  locked.plugins.dependencies[id].sha256 = pinned.oxpSha256;
  await writeFile(join(project, "oxitone.json"), JSON.stringify(locked));
  const catalog = await discoverOxpCatalogPlugins(project);
  const newer = catalog.plugins.find((p) => p.entry.pluginVersion === "1.2.0");
  // The lock belongs to 1.0.0. Another installed version can be added next to it.
  expect(newer?.entry.availability).toBe("available");
  expect(newer?.oxpRegistration).toEqual({ path: expect.stringContaining("@1.2.0.oxp") });
  expect(newer?.entry.sha256).toBeUndefined();
  expect((await resolveManifestOxpPlugins(project)).oxpPlugins[0]?.path).toBe(pinned.outputPath);
});

it("reports a damaged cache instead of silently ending background checks, and preserves the file", async () => {
  await runOxpCommand(["configure", "--registry", join(feed, "registry.json")]);
  await maintainOxpLibrary();
  const path = cachePath(profiles(await readSettings())[0]!);
  const errors = vi.spyOn(console, "error").mockImplementation(() => undefined);
  try {
    for (const damaged of [
      '{"formatVersion":1,"chec',
      '{"formatVersion":1,"checkedAt":1,"registry":{"formatVersion":1}}',
    ]) {
      await writeFile(path, damaged);
      errors.mockClear();
      expect(await dueSettings(Date.now() + 48 * hour)).toBeUndefined();
      expect(errors.mock.calls).toEqual([[expect.stringContaining(path)]]);
      expect(await readFile(path, "utf8")).toBe(damaged);
    }
    await rm(path);
    expect(await dueSettings()).toBeDefined();
  } finally {
    errors.mockRestore();
  }
});

it("rejects unknown settings and project formats before changing their files", async () => {
  const data = '{"formatVersion":42}';
  const path = join(project, "oxitone.json");
  await writeFile(path, data);
  await writeFile(settingsPath(), data);
  await expect(runOxpCommand(["configure", "--registry", join(feed, "registry.json")])).rejects.toMatchObject({
    code: ErrorCode.ProtocolVersionUnsupported,
  });
  await expect(runOxpCommand(["install", join(globalDir, "1.0.0.oxp"), "--project", project])).rejects.toMatchObject({
    code: ErrorCode.ProtocolVersionUnsupported,
  });
  expect(await readFile(settingsPath(), "utf8")).toBe(data);
  expect(await readFile(path, "utf8")).toBe(data);
  expect(await readdir(project)).toEqual(["oxitone.json"]);
});

it("refreshes the running DAW catalog after background installation and new directory creation without sending another graph", async () => {
  await runOxpCommand(["configure", "--registry", join(feed, "registry.json"), "--mode", "check"]);
  await mkdir(join(project, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../core", import.meta.url)),
    join(project, "node_modules/@oxitone/core"),
    "dir",
  );
  await writeFile(
    join(project, "oxitone.json"),
    JSON.stringify({
      formatVersion: 1,
      entry: "song.ts",
      plugins: { directories: ["custom"] },
    }),
  );
  await writeFile(
    join(project, "song.ts"),
    [
      "import { Project, wavetable } from '@oxitone/core';",
      "const project = new Project({name:'DAW catalog',seed:10});",
      "project.addChannel({name:'Synth',instrument:wavetable({level:0.2})});",
      "export default project;",
    ].join("\n"),
  );
  let current: DocumentView | undefined;
  let graphs = 0;
  const runner = new DawRunner(project, (frame) => {
    if (frame.type === "document" && frame.message.type === "event") current = frame.message.view;
    if (frame.type === "snapshot") graphs++;
  });
  try {
    await runner.start();
    expect(current?.status, current?.diagnostic?.message).toBe("ready");
    const initial = current!.revision;
    const has = (version: string) => current!.plugins.some((p) => p.pluginId === id && p.pluginVersion === version);
    const status = () => current!.plugins.find((p) => p.pluginId === id && p.pluginVersion === "1.0.0")?.registryStatus;
    await vi.waitFor(() => expect(status()?.status).toBe("available"), { timeout: 8_000, interval: 100 });
    expect(has("1.2.0")).toBe(false);
    await runOxpCommand(["configure", "--mode", "apply"]);
    await vi.waitFor(() => expect(status()?.status).toBe("installed"), { timeout: 10_000, interval: 100 });
    expect(has("1.2.0")).toBe(true);
    const test = await pack(join(project, "custom"), "1.1.0");
    await vi.waitFor(() => expect(has("1.1.0")).toBe(true), { timeout: 6_000, interval: 100 });
    await rm(test.outputPath);
    await vi.waitFor(() => expect(has("1.1.0")).toBe(false), { timeout: 6_000, interval: 100 });
    expect(current?.revision).toBe(initial);
    expect(current?.modified).toBe(false);
    expect(graphs).toBe(1);
  } finally {
    await runner.close();
  }
}, 30_000);
