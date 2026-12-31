import { test } from "node:test";
import assert from "node:assert/strict";
import { readPlan, selectVersions } from "./plan.mjs";
import { oxpPackageName, parseOxpPackageSpec } from "../../packages/oxp/dist/index.js";

test("official inventory has no examples, fixtures or host release numbers", async () => {
  const official = await readPlan("official");
  const ledger = { releases: [], revoked: [] };
  const plan = selectVersions(official, ledger);
  assert.equal(plan.length, 54);
  assert.ok(plan.every((p) => p.spec.startsWith("@oxitone/oxp-")));
  assert.throws(() => selectVersions(official, ledger, "fixture.gain"));
  assert.throws(() => selectVersions(official, ledger, "example.drums"));
  assert.equal(oxpPackageName("acme.gain"), "@acme/oxp-gain");
  for (const invalid of [
    "gain",
    "acme.gain@latest",
    "@acme/oxp-gain@^1",
    "@acme/oxp-gain@1.0.0+build",
    "@acme/oxp-gain/extra@1.0.0",
  ])
    assert.throws(() => parseOxpPackageSpec(invalid));
});

test("a plugin-only patch selects one package and never replaces an existing version", () => {
  const official = { versions: { "oxitone.patina": "1.0.0", "oxitone.eq": "1.0.0" } };
  const ledger = { releases: [], revoked: [] };
  ledger.releases = selectVersions(official, ledger);
  official.versions["oxitone.patina"] = "1.0.1";
  assert.deepEqual(
    selectVersions(official, ledger)
      .filter((p) => p.state === "pending")
      .map((p) => p.spec),
    ["@oxitone/oxp-patina@1.0.1"],
  );
  ledger.revoked = ["@oxitone/oxp-eq@1.0.0"];
  assert.equal(selectVersions(official, ledger, "oxitone.eq")[0].state, "revoked");
  official.versions["oxitone.eq"] = "0.9.0";
  assert.throws(() => selectVersions(official, ledger), /downgrade/);
});
