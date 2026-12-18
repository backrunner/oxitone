/** Measure solid source storage independently of project execution and audio rendering. */
import { strict as assert } from "node:assert";
import { createHash } from "node:crypto";
import { cp, mkdir, mkdtemp, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { cpus, platform, release, tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";
import { OXI_VERSION, packProject, unpackProject } from "../dist/source/index.js";

const workspace = await mkdtemp(join(tmpdir(), "oxitone-pack-bench-"));
const project = join(workspace, "Source");
const archive = join(workspace, "Take.oxi");
const restored = join(workspace, "Restored");
const iterations = 20;

async function contents(root) {
  const files = [];
  let size = 0;
  for (const path of (await readdir(root, { recursive: true })).sort()) {
    const file = join(root, path);
    if ((await stat(file)).isDirectory()) continue;
    const bytes = await readFile(file);
    size += bytes.length;
    files.push({ path, sha256: createHash("sha256").update(bytes).digest("hex") });
  }
  return { size, files };
}

function distribution(samples) {
  samples.sort((a, b) => a - b);
  const p = (q) => Number(samples[Math.ceil(q * samples.length) - 1].toFixed(2));
  return { p50Ms: p(0.5), p95Ms: p(0.95), p99Ms: p(0.99) };
}

async function measure(name) {
  const before = await contents(project);
  const pack = [],
    unpack = [];
  let storedBytes;
  for (let i = -1; i < iterations; i++) {
    const start = performance.now();
    await packProject(project, archive);
    const split = performance.now();
    await unpackProject(archive, restored);
    const end = performance.now();
    if (i >= 0) {
      pack.push(split - start);
      unpack.push(end - split);
    }
    assert.deepEqual(await contents(restored), before);
    const size = (await stat(archive)).size;
    storedBytes ??= size;
    assert.equal(storedBytes, size);
    await rm(archive);
    await rm(restored, { recursive: true });
  }
  return {
    name,
    files: before.files.length,
    sourceBytes: before.size,
    storedBytes,
    pack: distribution(pack),
    unpack: distribution(unpack),
  };
}

try {
  const source = fileURLToPath(new URL("../../../apps/preview/demo", import.meta.url));
  await mkdir(project);
  await cp(source, join(project, "src"), { recursive: true });
  await writeFile(
    join(project, "oxitone.json"),
    JSON.stringify({ formatVersion: 1, entry: "src/song.ts", sourceRoots: ["src"] }),
  );
  const measurements = [await measure("Glass Harbor sources")];
  // Low-redundancy input keeps the result independent of an installed sample library.
  const blob = Buffer.allocUnsafe(8 * 1024 * 1024);
  let value = 392;
  for (let i = 0; i < blob.length; i += 4) {
    value ^= value << 13;
    value ^= value >>> 17;
    value ^= value << 5;
    blob.writeUInt32LE(value >>> 0, i);
  }
  await mkdir(join(project, "assets"));
  await writeFile(join(project, "assets", "noise.bin"), blob);
  measurements.push(await measure("Sources with 8 MiB of deterministic noise"));
  console.log(
    JSON.stringify(
      {
        benchmark: "source-archive",
        format: OXI_VERSION,
        iterations,
        warmup: 1,
        cpu: cpus()[0].model,
        os: platform() + " " + release(),
        node: process.version,
        audioDevice: null,
        callbackP95Ms: null,
        callbackP99Ms: null,
        xruns: null,
        measurements,
      },
      null,
      2,
    ),
  );
} finally {
  await rm(workspace, { recursive: true, force: true });
}
