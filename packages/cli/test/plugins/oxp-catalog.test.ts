import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createOxpRegistry, currentTargetId, manageOxpUpdates, packOxp } from "@oxitone/oxp";
import { runOxpCommand } from "../../src/oxp.js";
import { maintainOxpLibrary } from "../../src/oxp/maintenance.js";
import { readSettings } from "../../src/oxp/settings.js";

let root: string;
let dir: string;
let registry: string;
beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "oxp-policy-"));
  dir = join(root, "global");
  registry = join(root, "registry.json");
  vi.stubEnv("OXITONE_PLUGINS_DIR", dir);
  vi.stubEnv("OXITONE_OXP_CONFIG", join(root, "settings.json"));
  vi.stubEnv("OXITONE_CACHE_DIR", join(root, "cache"));
  vi.stubEnv("CI", undefined);
  vi.stubEnv("OXITONE_NO_UPDATE_CHECK", undefined);
});
afterEach(async () => {
  vi.unstubAllEnvs();
  await rm(root, { recursive: true, force: true });
});

async function createFeed(tier: "official" | "verified" = "verified") {
  const scope = tier === "official" ? "oxitone" : "acme";
  const pluginId = scope + ".gain";
  const paths = [];
  for (const pluginVersion of ["1.0.0", "1.0.1"]) {
    const outputPath = join(root, pluginVersion + ".oxp");
    await packOxp({
      outputPath,
      plugin: {
        pluginId,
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
      targets: [{ target: currentTargetId(), bytes: Buffer.from(pluginVersion) }],
    });
    paths.push(outputPath);
  }
  const feed = await createOxpRegistry(paths);
  const publisher = { pluginId, tier, autoUpdate: true, blocked: false };
  feed.catalog = { publishers: [publisher], revoked: [] };
  const save = () => writeFile(registry, JSON.stringify(feed));
  await save();
  await runOxpCommand(["configure", "--registry", registry, "--mode", "apply"]);
  const spec = "@" + scope + "/oxp-gain";
  const install = (v: string) => runOxpCommand(["install", spec + "@" + v, "--global"]);
  await install("1.0.0");
  return { feed, save, spec, pluginId, publisher, install };
}

it("requires separate verified publisher approval, and scopes consent to this registry", async () => {
  const { spec } = await createFeed();
  await maintainOxpLibrary();
  expect(await readdir(dir)).toEqual(["acme.gain@1.0.0.oxp"]);
  await runOxpCommand(["configure", "--allow-verified", spec]);
  expect((await readSettings())?.mode).toBe("apply");
  await maintainOxpLibrary();
  expect(await readdir(dir)).toEqual(["acme.gain@1.0.0.oxp", "acme.gain@1.0.1.oxp"]);
  const other = join(root, "another.json");
  await writeFile(other, await readFile(registry));
  await runOxpCommand(["configure", "--registry", other]);
  expect((await readSettings())?.allowedVerified).toBeUndefined();
});

it("upgrades official packages, rejects blocked installs and preserves withdrawn local releases", async () => {
  const { feed, save, pluginId, publisher, install } = await createFeed("official");
  await maintainOxpLibrary();
  const newer = feed.releases.pop()!;
  feed.catalog!.revoked.push({ pluginId, pluginVersion: newer.pluginVersion, oxpSha256: newer.oxpSha256 });
  await save();
  const report = await manageOxpUpdates({ mode: "apply", source: { registry } });
  expect(report.plugins.map((p) => p.update?.status)).toEqual(["current", "revoked"]);
  await expect(install("1.0.1")).rejects.toThrow(/reviewed/);
  feed.catalog!.blockedScopes = ["@bad"];
  await save();
  await expect(runOxpCommand(["install", "@bad/oxp-unlisted@1.0.0", "--global"])).rejects.toThrow(/reviewed/);
  await expect(runOxpCommand(["registry", root])).rejects.toThrow(/review/);
  publisher.blocked = true;
  feed.releases = [];
  await save();
  await expect(install("1.0.0")).rejects.toThrow(/reviewed/);
  expect(await readdir(dir)).toHaveLength(2);
});

it("does not adopt unknown builds, mutable versions or an unconfigured official scope", async () => {
  await expect(runOxpCommand(["install", "@oxitone/oxp-test@1.0.0", "--global"])).rejects.toThrow(/reviewed/);
  await expect(runOxpCommand(["install", "@acme/oxp-test@latest", "--global"])).rejects.toThrow(/exact/);
  const { feed, save } = await createFeed("official");
  feed.releases.shift();
  await save();
  const report = await manageOxpUpdates({ mode: "apply", source: { registry } });
  expect(report.plugins[0]?.update?.status).toBe("unverified");
  expect(await readdir(dir)).toHaveLength(1);
});
