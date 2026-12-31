import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { parseArgs } from "node:util";
import { downloadOxpNpm } from "../../packages/oxp/dist/index.js";
import { readPlan } from "../oxp-release/plan.mjs";
import { validateLedger, reviewPolicy } from "./policy.mjs";
import { buildCatalog, signCatalog } from "./mirror.mjs";

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { base: { type: "string" }, receipts: { type: "string" } },
});
const [command, ...specs] = positionals;
const output = "target/oxp-catalog";
const ledger = await readPlan("releases");
const owners = await readPlan("publishers");
const official = await readPlan("official");

if (values.base) {
  if (!/^[0-9a-f]{40}$/.test(values.base)) throw new Error("Use a full base commit");
  const previous = execFileSync("git", ["show", values.base + ":registry/releases.json"], { encoding: "utf8" });
  validateLedger(ledger, JSON.parse(previous));
}

async function propose() {
  let additions = [];
  if (values.receipts) {
    const receipt = JSON.parse(await readFile(values.receipts, "utf8"));
    if (receipt.formatVersion !== 1 || receipt.signed !== true || !Array.isArray(receipt.releases))
      throw new Error("Only signed release receipts can be proposed");
    additions = receipt.releases;
  }
  for (const spec of specs) {
    const dir = await mkdtemp(join(tmpdir(), "oxp-propose-"));
    try {
      const { pkg, integrity } = await downloadOxpNpm(spec, dir);
      additions.push({ spec, integrity, oxpSha256: pkg.oxpSha256 });
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }
  if (!additions.length) throw new Error("Propose exact npm versions or --receipts <path>");
  const next = { ...ledger, releases: [...ledger.releases, ...additions] };
  validateLedger(next, ledger);
  const candidate = reviewPolicy(official, owners, next, process.env.OXP_TEAM_ID);
  const dir = await mkdtemp(join(tmpdir(), "oxp-candidate-"));
  try {
    await buildCatalog(join(dir, "catalog"), candidate);
    await mkdir("target", { recursive: true });
    await writeFile("target/oxp-proposal.json", JSON.stringify(next, null, 2) + "\n", { flag: "wx" });
    console.log("Review target/oxp-proposal.json for registry/releases.json");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

if (command === "propose") await propose();
else if (specs.length || values.receipts) throw new Error("Use propose for new versions");
else if (command === "sign") {
  await signCatalog(output, process.env.OXP_REGISTRY_SIGNING_KEY, process.env.OXP_REGISTRY_PUBLIC_KEY);
} else if (command === "check" || command === "build") {
  const reviewed = reviewPolicy(official, owners, ledger, process.env.OXP_TEAM_ID);
  await mkdir("target", { recursive: true });
  if (command === "build") await buildCatalog(output, reviewed);
  else {
    const dir = await mkdtemp(join(tmpdir(), "oxp-check-"));
    try {
      await buildCatalog(join(dir, "catalog"), reviewed);
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }
} else throw new Error("Use check, propose, build or sign");
