import { generateKeyPairSync, randomBytes, randomUUID, sign } from "node:crypto";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { maybeNotifyUpdateAvailable, writeUpdateCheckCache } from "../../src/upgrade/notifier.js";
import { createOxpRegistry, currentTargetId, packOxp, publishOxpNpm } from "@oxitone/oxp";
import { runOxpCommand } from "../../src/oxp.js";
import { maintainOxpLibrary, dueSettings } from "../../src/oxp/maintenance.js";
import { settingsPath, readSettings } from "../../src/oxp/settings.js";
import { discoverOxpCatalogPlugins } from "../../src/source/plugins/oxp-discovery.js";

vi.mock(import("@oxitone/oxp"), async (original) => ({
  ...(await original()),
  packOxpNpm: vi.fn().mockResolvedValue({ path: "unused", receipt: { spec: "@acme/oxp-gain@1.0.0" } }),
  publishOxpNpm: vi.fn(),
}));

const token = randomBytes(24).toString("base64url");
const licenseId = randomUUID();
const url = "https://vendor.example/v1/pro/registry.json";
const id = "acme.gain";
const command = (...args: string[]) => runOxpCommand(args);
const install = (version = "1.0.0") => command("install", id + "@" + version, "--global", "--source", "acme");
let root: string, globalDir: string, publicKey: string;
let requests: Request[];
let denied: string | undefined;
const configure = (...args: string[]) =>
  command(
    "configure",
    "--source",
    "acme",
    "--registry",
    url,
    "--public-key",
    publicKey,
    "--plugins",
    id,
    "--token-env",
    "VENDOR_TOKEN",
    "--license-id-env",
    "VENDOR_LICENSE",
    ...args,
  );
const pack = (outputPath: string, pluginVersion: string, binary = pluginVersion) =>
  packOxp({
    outputPath,
    plugin: {
      pluginId: id,
      pluginVersion,
      vendor: "Acme",
      displayName: "Gain",
      kind: "effect",
      abiMajor: 1,
      abiMinor: 0,
      minHostVersion: "0.1.0",
      parameters: [],
      sidechainInput: false,
      reportsTail: false,
      inputLayout: "stereo",
      outputLayout: "stereo",
    },
    targets: [{ target: currentTargetId(), bytes: Buffer.from(binary) }],
  });
const logs: string[] = [];
const capture = (value: string) => {
  logs.push(value);
};

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "oxp-private-"));
  globalDir = join(root, "global");
  publicKey = join(root, "key.pem");
  vi.stubEnv("OXITONE_PLUGINS_DIR", globalDir);
  vi.stubEnv("OXITONE_OXP_CONFIG", join(root, "config.json"));
  vi.stubEnv("OXITONE_CACHE_DIR", join(root, "cache"));
  vi.stubEnv("CI", undefined);
  vi.stubEnv("OXITONE_NO_UPDATE_CHECK", undefined);
  vi.stubEnv("VENDOR_TOKEN", token);
  vi.stubEnv("VENDOR_LICENSE", licenseId);
  const keys = generateKeyPairSync("ed25519");
  await writeFile(publicKey, keys.publicKey.export({ type: "spki", format: "pem" }));
  vi.stubEnv("SIGNING_KEY", keys.privateKey.export({ type: "pkcs8", format: "pem" }).toString());
  vi.spyOn(console, "log").mockImplementation(capture);
  vi.spyOn(console, "error").mockImplementation(capture);
  requests = [];
  denied = undefined;
  for (const version of ["1.0.0", "1.1.0"]) await pack(join(root, version + ".oxp"), version);
  await command(
    "registry",
    root,
    "--product-id",
    "pro",
    "--signing-key-env",
    "SIGNING_KEY",
    "--out",
    join(root, "assets"),
  );
  vi.stubGlobal("fetch", async (input: string, init: RequestInit) => {
    const req = new Request(input, init);
    requests.push(req);
    if (denied && input.endsWith(denied)) return new Response(token + licenseId, { status: 403 });
    if (req.headers.get("Authorization") !== "Bearer " + token || req.headers.get("X-Oxitone-License-Id") !== licenseId)
      return new Response(token + licenseId, { status: 401 });
    return new Response(await readFile(join(root, "assets", new URL(input).pathname)));
  });
});
afterEach(async () => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  await rm(root, { recursive: true, force: true });
  expect(
    logs
      .splice(0)
      .some((entry) => entry.includes(token) || entry.includes(licenseId) || entry.includes("BEGIN PRIVATE KEY")),
  ).toBe(false);
});

it("binds a signed product and authenticates the index, signature and archive on every install and update", async () => {
  await configure("--mode", "apply");
  expect((await readSettings())?.sources?.[0]).toMatchObject({
    productId: "pro",
    auth: { tokenEnv: "VENDOR_TOKEN", licenseIdEnv: "VENDOR_LICENSE" },
  });
  requests = [];
  await install();
  expect(requests.map((r) => r.url)).toEqual([url, url + ".sig", expect.stringMatching(/\/pro\/[a-f0-9]{64}\.oxp$/)]);
  await command("update", id, "--global", "--check");
  expect(JSON.parse(logs.at(-1)!).plugins[0]).toMatchObject({ source: "acme", update: { status: "available" } });
  await maintainOxpLibrary();
  expect(await dueSettings()).toBeUndefined();
  expect((await readdir(globalDir)).sort()).toEqual([id + "@1.0.0.oxp", id + "@1.1.0.oxp"]);
  const project = join(root, "oxitone.json");
  await writeFile(project, JSON.stringify({ formatVersion: 1, entry: "song.ts" }));
  await command("install", id + "@1.0.0", "--source", "acme", "--project", root);
  const manifest = await readFile(project, "utf8");
  expect(JSON.parse(manifest).plugins.dependencies[id].sha256).toMatch(/^[0-9a-f]{64}$/);
  expect(manifest).not.toContain("VENDOR_");
  expect(manifest).not.toContain("vendor.example");
  logs.push(manifest, await readFile(settingsPath(), "utf8"));
  for (const file of await readdir(join(root, "cache"))) logs.push(await readFile(join(root, "cache", file), "utf8"));
});

it("isolates authorization failures from the default feed, preserves local files and suppresses npm fallback", async () => {
  const registry = join(root, "registry.json");
  const feed = await createOxpRegistry([join(root, "1.0.0.oxp"), join(root, "1.1.0.oxp")]);
  feed.releases.push({ ...feed.releases[0]!, pluginId: "public.sample" });
  await writeFile(registry, JSON.stringify(feed));
  await command("configure", "--registry", registry, "--mode", "apply");
  await configure("--mode", "apply");
  await install();
  denied = "registry.json";
  const now = Date.now();
  await maintainOxpLibrary(now);
  expect((await dueSettings(now + 3600000))?.name).toBe("acme");
  const catalog = await discoverOxpCatalogPlugins(root);
  expect(catalog.plugins[0]?.entry.registryStatus?.status).toBe("failed");
  await command("scan", "--global");
  expect(JSON.parse(logs.at(-1)!)).toMatchObject({
    registryError: expect.stringContaining("403"),
    plugins: [{ source: "acme", pluginId: id }],
    registryOnly: [{ source: "default", pluginId: "public.sample" }],
  });
  expect(await readdir(globalDir)).toEqual([id + "@1.0.0.oxp"]);
  denied = ".oxp";
  await expect(install("1.1.0")).rejects.toThrow(/403/);
  await command("configure", "--source", "acme", "--mode", "off");
  requests = [];
  await expect(command("install", "@acme/oxp-gain@1.0.0", "--global")).rejects.toThrow(/bound/);
  await expect(command("update", id, "--registry", registry, "--global")).rejects.toThrow(/matches/);
  await expect(command("install", "other.fx@1.0.0", "--source", "acme")).rejects.toThrow(/bound/);
  await expect(install("latest")).rejects.toThrow(/exact/);
  await maintainOxpLibrary(now + 86400001);
  expect(requests).toHaveLength(0);
  expect(await readdir(globalDir)).toEqual([id + "@1.0.0.oxp"]);
  await command("configure", "--remove-source", "acme");
  expect((await readSettings())?.sources).toEqual([]);
});

it("keeps a verified index across local damage and drops it only when the vendor refuses an archive", async () => {
  await configure("--mode", "apply");
  await install();
  await writeFile(join(globalDir, "unrelated.oxp"), "damaged");
  const now = Date.now();
  const day = 86400000;
  const status = async () => {
    const { plugins } = await discoverOxpCatalogPlugins(root);
    return plugins.find((p) => p.entry.pluginId === id && p.entry.pluginVersion === "1.0.0")?.entry.registryStatus;
  };
  await maintainOxpLibrary(now);
  expect(await status()).toEqual({ status: "installed", version: "1.1.0", cached: false });
  expect(await dueSettings(now + 3600000)).toBeUndefined();
  await rm(join(globalDir, id + "@1.1.0.oxp"));
  denied = ".oxp";
  await maintainOxpLibrary(now + day);
  expect((await status())?.status).toBe("failed");
  expect((await dueSettings(now + day + 3600000))?.name).toBe("acme");
  denied = undefined;
  await rm(join(globalDir, id + "@1.0.0.oxp"));
  await pack(join(globalDir, id + "@1.0.0.oxp"), "1.0.0", "local build");
  await maintainOxpLibrary(now + 2 * day);
  expect((await status())?.status).toBe("digest-mismatch");
});

it("does not transfer secrets on reconfiguration or rewrite settings on failed checks", async () => {
  await configure("--product-id", "pro");
  const original = await readFile(settingsPath(), "utf8");
  await expect(command("configure", "--source", "default", "--mode", "off")).rejects.toThrow(/without --source/);
  denied = "registry.json";
  await expect(command("update", "--global")).rejects.toThrow(/403/);
  denied = undefined;
  await expect(configure("--product-id", "other")).rejects.toThrow(/product mismatch/);
  requests = [];
  const other = ["--registry", "https://other.example/registry.json", "--public-key", publicKey, "--plugins", id];
  await expect(command("configure", "--source", "other", ...other)).rejects.toThrow(/unique/);
  expect(requests).toHaveLength(0);
  await expect(command("configure", "--source", "acme", ...other)).rejects.toThrow(/401/);
  expect(requests[0]?.headers.has("Authorization")).toBe(false);
  expect(requests[0]?.headers.has("X-Oxitone-License-Id")).toBe(false);
  vi.stubEnv("VENDOR_LICENSE", undefined);
  await expect(install()).rejects.toThrow(/credentials/);
  expect(requests).toHaveLength(1);
  expect(await readFile(settingsPath(), "utf8")).toBe(original);
  const bad = JSON.parse(original);
  bad.sources[0].auth.token = token;
  await writeFile(settingsPath(), JSON.stringify(bad));
  await expect(command("configure")).rejects.toThrow(/environment variable names/);
  expect(await readFile(settingsPath(), "utf8")).toBe(JSON.stringify(bad));
});

it("keeps two vendor keys and credentials separate and refreshes the healthy source after the other fails", async () => {
  await configure();
  const betaToken = randomUUID();
  const betaUrl = "https://beta.example/registry.json";
  const betaKey = join(root, "beta.pem");
  const keys = generateKeyPairSync("ed25519");
  await writeFile(betaKey, keys.publicKey.export({ type: "spki", format: "pem" }));
  const feed = await createOxpRegistry([join(root, "1.0.0.oxp")]);
  feed.releases.push({ ...feed.releases[0]!, pluginId: "beta.pad" });
  feed.access = { productId: "pad", tokenRequired: true, licenseIdRequired: false };
  const raw = Buffer.from(JSON.stringify(feed));
  const signature = sign(null, raw, keys.privateKey);
  const first = globalThis.fetch;
  const seen: Request[] = [];
  vi.stubEnv("BETA_ACCESS", betaToken);
  vi.stubGlobal("fetch", async (input: string, init: RequestInit) => {
    if (input.startsWith(url)) return first(input, init);
    seen.push(new Request(input, init));
    return new Response(input === betaUrl ? raw : signature);
  });
  await command(
    "configure",
    "--source",
    "beta",
    "--plugins",
    "beta.pad",
    "--token-env",
    "BETA_ACCESS",
    "--registry",
    betaUrl,
    "--public-key",
    betaKey,
  );
  denied = "registry.json";
  await command("scan", "--global");
  const report = JSON.parse(logs.at(-1)!);
  expect(report.registryOnly).toEqual([{ source: "beta", pluginId: "beta.pad", pluginVersion: "1.0.0" }]);
  expect(report.registryError).toMatch(/acme.*403/);
  await maintainOxpLibrary();
  expect(seen.map((r) => r.url)).toEqual(
    Array(3)
      .fill([betaUrl, betaUrl + ".sig"])
      .flat(),
  );
  expect(
    seen.every(
      (r) => r.headers.get("Authorization") === "Bearer " + betaToken && !r.headers.has("X-Oxitone-License-Id"),
    ),
  ).toBe(true);
  expect(
    requests.every(
      (r) =>
        r.headers.get("Authorization") === "Bearer " + token && r.headers.get("X-Oxitone-License-Id") === licenseId,
    ),
  ).toBe(true);
  expect(logs.join("")).not.toContain(betaToken);
});

it("guards private packages against public npm staging and keeps the CLI updater out of credential-bearing commands", async () => {
  await configure();
  await expect(command("publish", "unused.oxp", "--repository", "acme/gain", "--stage")).rejects.toThrow(
    /Refusing public npm/,
  );
  expect(publishOxpNpm).not.toHaveBeenCalled();
  const env = { OXITONE_CACHE_DIR: join(root, "notifier"), OXITONE_FORCE_UPDATE_CHECK: "1" };
  writeUpdateCheckCache("99.0.0", Date.now(), env);
  maybeNotifyUpdateAvailable("oxp", env);
  expect(console.error).not.toHaveBeenCalled();
});
