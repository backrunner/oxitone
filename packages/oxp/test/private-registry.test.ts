import { generateKeyPairSync, randomUUID, sign } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { type OxpRegistry, type OxpRelease } from "@oxitone/protocol";
import {
  currentTargetId,
  fetchOxpRelease,
  normalizeRegistrySource,
  parseOxpRegistry,
  readOxpRegistry,
  revokedOxp,
  writeOxpRegistry,
  type OxpRegistrySource,
} from "../src/index.js";

const registry = "https://example.invalid/v1/pro/registry.json";
const access = { productId: "pro", tokenRequired: true, licenseIdRequired: true };
const token = randomUUID();
const licenseId = randomUUID();
const { privateKey, publicKey } = generateKeyPairSync("ed25519");
let root: string;
let source: OxpRegistrySource;

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "oxp-auth-"));
  const key = join(root, "public.pem");
  await writeFile(key, publicKey.export({ type: "spki", format: "pem" }));
  source = { registry, productId: "pro", publicKey: key, auth: () => ({ token, licenseId }) };
});
afterEach(async () => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  await rm(root, { recursive: true, force: true });
});

function serve(index: OxpRegistry) {
  const raw = Buffer.from(JSON.stringify(index));
  const signature = sign(null, raw, privateKey);
  const calls = vi.fn(async (url: string, init: RequestInit) => {
    const headers = new Headers(init.headers);
    if (headers.get("Authorization") === "Bearer " + token && headers.get("X-Oxitone-License-Id") === null) {
      return new Response(url.endsWith(".sig") ? signature : raw);
    }
    throw new Error(token);
  });
  vi.stubGlobal("fetch", calls);
  return calls;
}

it("enforces the signed product and credentials even on a server returning 200 without a license", async () => {
  const bearer = { ...source, auth: () => ({ token }) };
  const index: OxpRegistry = { formatVersion: 1, releases: [], access };
  serve(index);
  await expect(readOxpRegistry(bearer)).rejects.toThrow(/401/);
  serve({ ...index, access: { ...access, licenseIdRequired: false } });
  expect((await readOxpRegistry(bearer)).access?.productId).toBe("pro");
  serve({ formatVersion: 1, releases: [] });
  await expect(readOxpRegistry(bearer)).rejects.toThrow(/product mismatch/);
});

it("rejects a non-HTTPS private source, URL secrets, cross-origin archives and malformed header values before sending", async () => {
  const fetchMock = vi.fn();
  vi.stubGlobal("fetch", fetchMock);
  for (const location of [
    join(root, "registry.json"),
    "http://vendor.example/registry.json",
    registry + "?",
    registry + "#key",
    "https://user:secret@example.invalid/registry.json",
    registry + "?token=value",
  ]) {
    expect(() => normalizeRegistrySource({ ...source, registry: location })).toThrow();
  }
  for (const file of [
    "https://evil.invalid/secret.oxp",
    "//evil.invalid/x.oxp",
    "%2e%2e/foo.oxp",
    "..\\evil.oxp",
    "../x.oxp",
  ]) {
    await expect(fetchOxpRelease(source, { file } as OxpRelease, join(root, "file"))).rejects.toThrow(/sibling/);
  }
  for (const auth of [
    () => ({ token: "bad\r\nInjected:" }),
    () => ({ licenseId: "a b" }),
    () => ({}),
    () => {
      throw new Error(token);
    },
  ]) {
    await expect(readOxpRegistry({ ...source, auth })).rejects.toThrow(/^Missing or invalid OXP registry credentials$/);
  }
  expect(fetchMock).not.toHaveBeenCalled();
});

it("redacts credentials from transport errors, redirects and server response bodies", async () => {
  for (const status of [302, 401, 403, 500]) {
    vi.stubGlobal(
      "fetch",
      async () => new Response(token + licenseId, { status, headers: { Location: registry + "?" + token } }),
    );
    const failure = await readOxpRegistry(source).catch((error) => error);
    expect(failure.message).toContain("HTTP " + status);
    expect(JSON.stringify(failure) + failure.message).not.toContain(token);
  }
  vi.stubGlobal("fetch", async () => {
    throw new Error(licenseId);
  });
  await expect(readOxpRegistry(source)).rejects.toThrow(/^OXP registry request failed$/);
});

it("starts each transfer budget after a credential prompt has been answered", async () => {
  const budgets: AbortController[] = [];
  vi.spyOn(AbortSignal, "timeout").mockImplementation(() => {
    const budget = new AbortController();
    budgets.push(budget);
    return budget.signal;
  });
  const served = serve({ formatVersion: 1, releases: [], access: { ...access, licenseIdRequired: false } });
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    init.signal?.throwIfAborted();
    return served(url, init);
  });
  // Everything started before the answer has expired while the user was deciding.
  const auth = async () => {
    for (const budget of budgets) budget.abort();
    return { token };
  };
  expect((await readOxpRegistry({ ...source, auth })).access?.productId).toBe("pro");
  const release = { file: "example.oxp" } as OxpRelease;
  await expect(fetchOxpRelease({ ...source, auth }, release, join(root, "file"))).rejects.toThrow();
  expect(served.mock.lastCall?.[0]).toMatch(/\/example\.oxp$/);
});

it("keeps a private index out of local sources and never rebuilds over it", async () => {
  const path = join(root, "registry.json");
  const original = JSON.stringify({ formatVersion: 1, releases: [], access });
  await writeFile(path, original);
  await expect(readOxpRegistry({ registry: path })).rejects.toThrow(/authenticated HTTPS source/);
  await expect(writeOxpRegistry(root)).rejects.toThrow(/authenticated HTTPS source/);
  expect(await readFile(path, "utf8")).toBe(original);
});

it("keeps personal data out of product policies and rejects revoked or reserved releases", () => {
  const revoked = { pluginId: "example.effect", pluginVersion: "1.0.0", oxpSha256: "a".repeat(64) };
  const index = { formatVersion: 1, releases: [], access: { ...access, revoked: [revoked] } };
  expect(revokedOxp(parseOxpRegistry(index), revoked.pluginId, revoked.pluginVersion)).toBe(true);
  for (const change of [
    { token },
    { licenseId },
    { productId: "../pro" },
    { tokenRequired: false, licenseIdRequired: false },
  ]) {
    expect(() => parseOxpRegistry({ ...index, access: { ...access, ...change } })).toThrow();
  }
  expect(() => parseOxpRegistry({ ...index, catalog: { publishers: [], revoked: [] } })).toThrow(/mix/);
  const row = {
    ...revoked,
    file: "example.oxp",
    kind: "effect",
    vendor: "Acme",
    abiMajor: 1,
    abiMinor: 0,
    minHostVersion: "0.1.0",
    targets: { [currentTargetId()]: "a".repeat(64) },
  };
  expect(() => parseOxpRegistry({ ...index, releases: [row] })).toThrow(/revoked/);
  expect(() => parseOxpRegistry({ ...index, access, releases: [{ ...row, pluginId: "oxitone.reserved" }] })).toThrow(
    /Unapproved/,
  );
});
