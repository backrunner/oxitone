import { mkdtemp, readFile, readdir, mkdir, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { gunzipSync, gzipSync } from "node:zlib";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { currentTargetId, downloadOxpNpm, packOxp, packOxpNpm, verifyOxpTarball } from "../src/index.js";
import { npmIntegrity, unpackOxpTar } from "../src/npm/archive.js";

let dir: string;
beforeEach(async () => {
  dir = await mkdtemp(join(tmpdir(), "oxp-npm-test-"));
});
afterEach(async () => {
  vi.unstubAllGlobals();
  await rm(dir, { force: true, recursive: true });
});

async function packed() {
  const input = await packOxp({
    outputPath: join(dir, "in.oxp"),
    plugin: {
      pluginId: "acme.gain",
      pluginVersion: "1.0.0",
      minHostVersion: "0.1.0",
      vendor: "Acme",
      displayName: "Gain",
      abiMajor: 1,
      abiMinor: 0,
      kind: "effect",
      inputLayout: "stereo",
      outputLayout: "stereo",
      reportsTail: false,
      sidechainInput: false,
      parameters: [],
    },
    targets: [{ target: currentTargetId(), bytes: Buffer.from("Test data") }],
  });
  const { path, receipt } = await packOxpNpm(input.outputPath, { repository: "acme/gain", outputDirectory: dir });
  const bytes = await readFile(path);
  const metadata = {
    name: "@acme/oxp-gain",
    version: "1.0.0",
    dist: { integrity: receipt.integrity, tarball: "https://registry.npmjs.org/@acme/oxp-gain/-/oxp-gain-1.0.0.tgz" },
  };
  return { bytes, input, receipt, metadata };
}

it("round trips an offline npm pack, downloads only the pinned tarball and ignores project npm config", async () => {
  const { bytes, input, receipt, metadata } = await packed();
  const files = unpackOxpTar(bytes);
  expect([...files.keys()].sort()).toEqual(["README.md", "index.d.ts", "package.json", "plugin.oxp"]);
  expect(files.get("plugin.oxp")).toEqual(await readFile(input.outputPath));
  const request = vi
    .fn()
    .mockImplementationOnce(() => Response.json(metadata))
    .mockImplementationOnce(() => new Response(bytes));
  vi.stubGlobal("fetch", request);
  const { pkg } = await downloadOxpNpm(receipt.spec, dir, receipt.integrity);
  expect(pkg.oxpSha256).toBe(input.oxpSha256);
  expect(request.mock.calls.map((c) => c[0])).toEqual([
    "https://registry.npmjs.org/@acme%2foxp-gain/1.0.0",
    metadata.dist.tarball,
  ]);
  expect(request.mock.calls.every((c) => c[1].redirect === "error")).toBe(true);
}, 20000);

it("rejects mismatched hashes, alternate URLs and untrusted archive entries", async () => {
  const { bytes, receipt, metadata } = await packed();
  const request = vi
    .fn()
    .mockImplementation(() =>
      Response.json({ ...metadata, dist: { ...metadata.dist, tarball: "https://example.invalid/plugin.tgz" } }),
    );
  vi.stubGlobal("fetch", request);
  await expect(downloadOxpNpm(receipt.spec, dir)).rejects.toThrow(/metadata/);
  expect(request).toHaveBeenCalledTimes(1);
  await expect(verifyOxpTarball(bytes, receipt.spec, dir, "sha512-")).rejects.toThrow(/integrity/);
  await expect(verifyOxpTarball(bytes, "@other/oxp-gain@1.0.0", dir, receipt.integrity)).rejects.toThrow(/identity/);
  expect((await readdir(dir)).filter((file) => file.startsWith("other."))).toEqual([]);
  const tar = gunzipSync(bytes);
  const altered = Buffer.from(tar);
  altered.write("../evil", 0);
  expect(() => unpackOxpTar(gzipSync(altered))).toThrow();
  const code = Buffer.from(tar.toString("latin1").replace('"keywords"', '"scripts" '), "latin1");
  const injected = gzipSync(code);
  await mkdir(join(dir, "review"));
  await expect(verifyOxpTarball(injected, receipt.spec, join(dir, "review"), npmIntegrity(injected))).rejects.toThrow(
    /metadata/,
  );
}, 20000);
