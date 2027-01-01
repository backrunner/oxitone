import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash, generateKeyPairSync, randomBytes, randomUUID } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import {
  currentTargetId,
  fetchOxpRelease,
  packOxp,
  readOxpRegistry,
  writePrivateOxpRegistry,
} from "../../packages/oxp/dist/index.js";
import { parseConfigFileTextToJson } from "typescript";
import worker from "./worker.mjs";

const origin = "https://vendor.example";
const base = origin + "/v1/pro/";
const token = randomBytes(32).toString("base64url");
const licenseId = randomUUID();
const grant = {
  licenseId,
  tokenSha256: createHash("sha256").update(token).digest("hex"),
  products: ["pro"],
  expiresAt: new Date(Date.now() + 86400000).toISOString(),
};
const headers = { Authorization: "Bearer " + token, "X-Oxitone-License-Id": licenseId };
const store = (...grants) => JSON.stringify({ formatVersion: 1, grants });

test("authenticate every file before storage, even when a caller knows the digest", async () => {
  const raw = await readFile(new URL("./wrangler.jsonc", import.meta.url), "utf8");
  const { config, error } = parseConfigFileTextToJson("wrangler.jsonc", raw);
  assert.equal(error, undefined);
  assert.equal(config.assets.run_worker_first, true);
  let count = 0;
  const ASSETS = {
    async fetch(req) {
      count++;
      assert.equal(req.headers.has("Authorization"), false);
      assert.equal(req.headers.has("X-Oxitone-License-Id"), false);
      assert.equal(req.headers.has("Cookie"), false);
      return new Response("asset");
    },
  };
  for (const file of ["registry.json", "registry.json.sig", "a".repeat(64) + ".oxp"]) {
    const get = (h, licenses = store(grant)) =>
      worker.fetch(new Request(base + file, { headers: h }), { ASSETS, OXP_LICENSES: licenses });
    for (const supplied of [
      {},
      { Authorization: headers.Authorization },
      { ...headers, Authorization: "Bearer invalid" },
      { ...headers, "X-Oxitone-License-Id": "unknown" },
    ]) {
      const result = await get(supplied);
      assert.equal(result.status, 401);
      assert.match(result.headers.get("WWW-Authenticate"), /Bearer/);
      assert.match(result.headers.get("Cache-Control"), /no-store/);
      assert.equal(await result.text(), "");
    }
    for (const change of [{ expiresAt: new Date(0).toISOString() }, { disabled: true }, { products: ["starter"] }]) {
      assert.equal((await get(headers, store({ ...grant, ...change }))).status, 403);
    }
    for (const bad of [
      "",
      store(grant, grant),
      store({ ...grant, expiresAt: "invalid" }),
      store({ ...grant, disabled: 1 }),
    ]) {
      assert.equal((await get(headers, bad)).status, 503);
    }
    assert.equal(count, 0);
    const ok = await get({ ...headers, Cookie: "unrelated" });
    assert.equal(ok.status, 200);
    assert.match(ok.headers.get("Cache-Control"), /no-store/);
    assert.equal(count, 1);
    count = 0;
  }
});

test("rejects unsupported methods, insecure requests, unlisted paths and upstream redirects", async () => {
  const env = { OXP_LICENSES: store(grant), ASSETS: { fetch: () => Response.redirect(origin) } };
  for (const path of [
    "registry.json?key=123",
    "secret.pem",
    "nested/registry.json",
    "../registry.json",
    "download.oxp",
  ]) {
    assert.equal((await worker.fetch(new Request(base + path, { headers }), env)).status, 404);
  }
  const url = base + "registry.json";
  for (const method of ["POST", "PUT", "HEAD", "DELETE"]) {
    assert.equal((await worker.fetch(new Request(url, { headers, method }), env)).status, 405);
  }
  assert.equal((await worker.fetch(new Request(url.replace("https:", "http:"), { headers }), env)).status, 404);
  assert.equal((await worker.fetch(new Request(url, { headers }), env)).status, 503);
});

test("offline signing, custom credentials and the Worker serve a complete non-npm release", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "oxp-worker-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const keyPath = join(dir, "public.pem");
  await writeFile(keyPath, publicKey.export({ type: "spki", format: "pem" }));
  await packOxp({
    outputPath: join(dir, "delay.oxp"),
    plugin: {
      pluginId: "acme.pro.delay",
      pluginVersion: "1.0.0",
      vendor: "Acme",
      displayName: "Delay",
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
    targets: [{ target: currentTargetId(), bytes: Buffer.from("inert") }],
  });
  const outputDirectory = join(dir, "assets");
  const options = {
    outputDirectory,
    signingKey: privateKey,
    access: { productId: "pro", tokenRequired: true, licenseIdRequired: true },
  };
  const built = await writePrivateOxpRegistry(dir, options);
  await assert.rejects(writePrivateOxpRegistry(dir, options), /fresh/);
  const bytes = await readFile(built.path, "utf8");
  assert.equal(bytes.includes(licenseId) || bytes.includes(token), false);
  const calls = [];
  const env = {
    OXP_LICENSES: store(grant),
    ASSETS: {
      async fetch(req) {
        const path = new URL(req.url).pathname;
        calls.push(path);
        return new Response(await readFile(join(outputDirectory, path)));
      },
    },
  };
  t.mock.method(globalThis, "fetch", async (url, init) => {
    assert.equal(init.redirect, "error");
    assert.equal(init.credentials, "omit");
    assert.equal(init.cache, "no-store");
    return worker.fetch(new Request(url, init), env);
  });
  let resolves = 0;
  const source = {
    registry: base + "registry.json",
    publicKey: keyPath,
    productId: "pro",
    auth: async () => {
      resolves++;
      return { token, licenseId };
    },
  };
  const index = await readOxpRegistry(source);
  const release = index.releases[0];
  assert.equal(release.file, release.oxpSha256 + ".oxp");
  const pkg = await fetchOxpRelease(source, release, join(dir, "install.oxp"));
  assert.equal(pkg.manifest.plugin.pluginId, "acme.pro.delay");
  assert.equal(resolves, 2);
  assert.deepEqual(calls, ["/v1/pro/registry.json", "/v1/pro/registry.json.sig", "/v1/pro/" + release.file]);
  await assert.rejects(readOxpRegistry({ ...source, productId: "basic" }), /product mismatch/);
  env.OXP_LICENSES = store({ ...grant, disabled: true });
  await assert.rejects(fetchOxpRelease(source, release, join(dir, "blocked.oxp")), /403/);
  await assert.rejects(readOxpRegistry({ ...source, auth: () => ({ licenseId }) }), /401/);
});
