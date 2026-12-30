/** From macOS Launch Services to a document and matching audio graph. Build Oxitone.app first. */
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { cpus, release, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchArguments } from "../scripts/smoke/daw-launch.mjs";

const app = resolve("target/release/Oxitone.app");
const demo = readFileSync(join(app, "Contents/Resources/Glass Harbor.oxi"));
const scenarios = ["folder", "archive", "demo"];
const rounds = 6;
const root = mkdtempSync(join(realpathSync(tmpdir()), "oxitone-launch-"));

async function launch(kind, round) {
  const project = join(root, `夜航 ${round} ${kind}` + (kind === "folder" ? "" : ".oxi"));
  const log = project + ".log";
  writeFileSync(log, "");
  const args = launchArguments(app, log, "launched", ["--args", kind === "demo" ? "--demo" : "--create", project]);
  let bridgeMs, documentAndGraphMs;
  function observe() {
    const events = readFileSync(log, "utf8");
    const elapsed = performance.now() - start;
    if (events.includes("Oxitone document bridge")) bridgeMs ??= elapsed;
    if (events.includes("Desktop launched verified")) documentAndGraphMs ??= elapsed;
  }
  const start = performance.now();
  const child = spawn("/usr/bin/open", ["-g", ...args], {
    timeout: 45_000,
    stdio: ["ignore", "ignore", "inherit"],
  });
  const timer = setInterval(observe, 20);
  try {
    const [status] = await once(child, "exit");
    observe();
    const includingShutdownMs = performance.now() - start;
    assert.equal(status, 0);
    assert(bridgeMs && documentAndGraphMs, readFileSync(log, "utf8"));
    if (kind === "folder") assert(statSync(join(project, "src/song.ts")).isFile());
    if (kind === "archive") assert(statSync(project).size > 0);
    if (kind === "demo") assert.deepEqual(readFileSync(project), demo);
    return { kind, round, bridgeMs, documentAndGraphMs, includingShutdownMs };
  } finally {
    clearInterval(timer);
  }
}

try {
  const runs = [];
  for (let round = 0; round <= rounds; round++) {
    for (let index = 0; index < scenarios.length; index++) {
      runs.push(await launch(scenarios[(index + round) % scenarios.length], round));
    }
  }
  const summary = {};
  for (const kind of scenarios) {
    const times = runs
      .filter((r) => r.kind === kind && r.round > 0)
      .map((r) => r.documentAndGraphMs)
      .sort((a, b) => a - b);
    const percentile = (n) => times[Math.ceil(n * times.length) - 1];
    summary[kind] = { p50Ms: percentile(0.5), p95Ms: percentile(0.95), p99Ms: percentile(0.99) };
  }
  console.log(
    JSON.stringify(
      {
        benchmark: "daw-startup",
        cpu: cpus()[0].model,
        os: process.platform + " " + release(),
        device: "simulated",
        sampleRate: 48_000,
        blockSize: 128,
        callbackP95: null,
        callbackP99: null,
        xruns: null,
        warmup: 1,
        rounds,
        summary,
        runs,
      },
      null,
      2,
    ),
  );
} finally {
  rmSync(root, { recursive: true, force: true });
}
