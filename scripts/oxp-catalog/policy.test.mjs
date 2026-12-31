import { test } from "node:test";
import { generateKeyPairSync } from "node:crypto";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";
import { readOxpRegistry, parseOxpRegistry } from "../../packages/oxp/dist/index.js";
import { readPlan } from "../oxp-release/plan.mjs";
import { reviewPolicy, validateLedger } from "./policy.mjs";
import { checkStatement } from "./provenance.mjs";
import { writeIndex, signCatalog } from "./mirror.mjs";

const digest = Buffer.alloc(64, 1);
const release = {
  spec: "@acme/oxp-gain@1.0.1",
  oxpSha256: "d".repeat(64),
  integrity: "sha512-" + digest.toString("base64"),
};
const ledger = { formatVersion: 1, releases: [release], revoked: [] };
const publisher = {
  repository: "acme/fx",
  workflow: "publish.yml",
  ref: "refs/heads/main",
  teamId: "ABCDE12345",
  redistribute: true,
  autoUpdate: true,
};
const official = await readPlan("official");
const config = await readPlan("publishers");

test("reviewed packages require an exact owner, reserved scope, permission and immutable receipt", () => {
  const owners = { ...config, verified: { "acme.gain": publisher } };
  assert.throws(() => reviewPolicy(official, config, ledger), /Unapproved/);
  const active = reviewPolicy(official, owners, ledger);
  assert.equal(active.active[0].release, release);
  assert.throws(() => reviewPolicy(official, { ...owners, verified: { "oxitone.eq": publisher } }, ledger), /Reserved/);
  assert.throws(() =>
    reviewPolicy(official, { ...owners, verified: { "acme.gain": { ...publisher, redistribute: false } } }, ledger),
  );
  assert.throws(
    () => validateLedger({ ...ledger, releases: [{ ...release, oxpSha256: "f".repeat(64) }] }, ledger),
    /append-only/,
  );
  const revoked = { ...ledger, revoked: [release.spec] };
  assert.throws(() => validateLedger(ledger, revoked), /append-only/);
  assert.equal(reviewPolicy(official, owners, revoked).active.length, 0);
  const denied = reviewPolicy(official, { ...owners, blocked: ["@acme"] }, ledger);
  assert.equal(denied.active.length, 0);
  assert.equal(denied.catalog.publishers.find((p) => p.pluginId === "acme.gain").blocked, true);
  assert.throws(() =>
    parseOxpRegistry({
      formatVersion: 1,
      releases: [],
      catalog: {
        publishers: [{ pluginId: "acme.gain", tier: "official", autoUpdate: true, blocked: false }],
        revoked: [],
      },
    }),
  );
});

test("SLSA subject binds the npm name, SHA-512 and GitHub workflow ref", () => {
  const workflow = {
    ref: publisher.ref,
    path: ".github/workflows/publish.yml",
    repository: "https://github.com/acme/fx",
  };
  const subject = [{ name: "pkg:npm/%40acme/oxp-gain@1.0.1", digest: { sha512: digest.toString("hex") } }];
  const statement = {
    predicateType: "https://slsa.dev/provenance/v1",
    subject,
    predicate: { buildDefinition: { externalParameters: { workflow } } },
  };
  checkStatement(statement, release, publisher);
  assert.throws(() => checkStatement(statement, { ...release, spec: "@acme/oxp-gain@1.0.2" }, publisher));
  assert.throws(() => checkStatement(statement, release, { ...publisher, ref: "refs/heads/test" }));
  assert.throws(() => checkStatement(statement, { ...release, integrity: "sha512-AAAA" }, publisher));
});

test("only the signed exact catalog is readable with its pinned public key", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxp-catalog-test-"));
  try {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pem = publicKey.export({ type: "spki", format: "pem" });
    const source = { registry: join(dir, "registry.json"), publicKey: join(dir, "test.pem") };
    const { catalog } = reviewPolicy(official, config, { formatVersion: 1, releases: [], revoked: [] });
    await writeIndex(dir, [], catalog);
    await signCatalog(dir, privateKey.export({ type: "pkcs8", format: "pem" }), pem);
    await writeFile(source.publicKey, pem);
    assert.deepEqual((await readOxpRegistry(source)).catalog, catalog);
    await writeFile(source.registry, "{}");
    await assert.rejects(() => readOxpRegistry(source), /signature/);
  } finally {
    await rm(dir, { force: true, recursive: true });
  }
});
