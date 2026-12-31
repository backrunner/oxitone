import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { openOxp, publishOxpNpm, verifyOxpTarball } from "../../packages/oxp/dist/index.js";
import { buildOxpPlugins } from "../build-oxp-plugins.mjs";
import { reviewPolicy } from "../oxp-catalog/policy.mjs";
import { readPlan, selectVersions, reconcileNpm } from "./plan.mjs";
import { universalPlugins, verifyArchitectures, verifyDeveloperId } from "./universal.mjs";
import { prepareBatch } from "./batch.mjs";

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    plugins: { type: "string" },
    out: { type: "string" },
    signed: { type: "boolean" },
    "check-npm": { type: "boolean" },
  },
});
const command = positionals[0];
if (positionals.length !== 1 || !["plan", "build", "stage"].includes(command))
  throw new Error("Use plan, build or stage");
const directory = resolve(values.out ?? "target/oxp-release");
const official = await readPlan("official");
const ledger = await readPlan("releases");
const owners = await readPlan("publishers");
const { catalog } = reviewPolicy(official, owners, ledger, process.env.OXP_TEAM_ID);
const plan = selectVersions(official, ledger, values.plugins);
if (values["check-npm"] || command === "stage" || values.signed) await reconcileNpm(plan);
for (const row of plan) {
  if (catalog.publishers.some((p) => p.pluginId === row.id && p.blocked)) row.state = "blocked";
}
const pending = plan.filter((r) => r.state === "pending");
console.table(plan);
console.log(pending.length, "pending of", plan.length, "selected");

async function build() {
  if (process.platform !== "darwin") throw new Error("Use a macOS runner with both Rust targets");
  if (!pending.length) throw new Error("No pending releases");
  await mkdir(resolve(directory, ".."), { recursive: true });
  await mkdir(directory);
  process.env.MACOSX_DEPLOYMENT_TARGET ??= "13.0";
  // A Homebrew rustc can shadow rustup and miss the installed foreign target.
  if (!process.env.RUSTC) process.env.RUSTC = execFileSync("rustup", ["which", "rustc"], { encoding: "utf8" }).trim();
  const ids = pending.map((r) => r.id);
  await buildOxpPlugins({ outDir: join(directory, "host"), plugins: ids, profile: "release", force: true });
  await universalPlugins(directory, ids, !!values.signed);
  await prepareBatch(directory, pending, !!values.signed);
  console.log("Batch ready for review", join(directory, "receipts.json"));
}

// Only the approved main-branch job stages a signed batch. Never upload from a dry-run directory.
async function stage() {
  if (process.env.GITHUB_WORKFLOW_REF !== "backrunner/oxitone/.github/workflows/oxp-publish.yml@refs/heads/main")
    throw new Error("Use the protected OXP workflow to stage the official batch");
  const receipt = JSON.parse(await readFile(join(directory, "receipts.json"), "utf8"));
  if (
    receipt.formatVersion !== 1 ||
    receipt.signed !== true ||
    !pending.length ||
    receipt.releases.length !== pending.length
  )
    throw new Error("Signed batch and pending plan differ");
  const tarballs = [];
  const dir = await mkdtemp(join(directory, "review-"));
  try {
    for (const [i, { id, spec }] of pending.entries()) {
      const record = receipt.releases[i];
      if (record.spec !== spec) throw new Error("Unexpected batch member " + spec);
      const archive = join(directory, "npm", spec.slice(1).replace("/", "-").replace("@", "-") + ".tgz");
      const { pkg, repository } = await verifyOxpTarball(await readFile(archive), spec, dir, record.integrity);
      if (pkg.oxpSha256 !== record.oxpSha256 || repository !== owners.official.repository)
        throw new Error("Wrong OXP digest or repository");
      const handle = await openOxp(pkg.path);
      const file = join(dir, id + ".dylib");
      if (pkg.targets.length !== 1 || pkg.targets[0] !== "darwin-universal") throw new Error("Wrong plugin target");
      await writeFile(file, await handle.readEntry(handle.manifest.targets["darwin-universal"].entry));
      verifyArchitectures(file);
      verifyDeveloperId(file, process.env.OXP_TEAM_ID);
      tarballs.push({ path: archive, receipt: record });
    }
    for (const tarball of tarballs) await publishOxpNpm(tarball, "stage", true);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

if (command === "build") await build();
if (command === "stage") await stage();
