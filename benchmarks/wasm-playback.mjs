// Compare full Wasm builds on the same prepared song. No audio context or output device.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { cpus, release } from "node:os";
import { resolve } from "node:path";
import { WasmEngine } from "../packages/web/dist/wasm.js";

const [, , scalarPath, previousPath] = process.argv;
assert(scalarPath, "Usage: node benchmarks/wasm-playback.mjs <scalar.wasm> [previous.wasm]");
const root = resolve("target/examples/after-the-horizon");
const current = new URL("../packages/web/dist/oxitone.wasm", import.meta.url);
const song = JSON.parse(await readFile(resolve(root, "report.json"), "utf8")).songs.find(
  (entry) => entry.slug === "after-the-horizon",
);
const snapshot = JSON.parse(await readFile(resolve(root, song.slug + ".snapshot.json"), "utf8"));
const bars = [40, 48, 56, 24];
const warmup = 200,
  blocks = 4000;
const { sampleRate, blockSize } = snapshot;
const budgetUs = (blockSize * 1e6) / sampleRate;
const threadClock = typeof process.threadCpuUsage === "function";
const fingerprint = (bytes) => createHash("sha256").update(bytes).digest("hex");

async function load(label, path) {
  const bytes = await readFile(path);
  const module = await WebAssembly.compile(bytes);
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  return { label, sha256: fingerprint(bytes), engine: await WasmEngine.create(module) };
}

function stats(times) {
  times.sort((a, b) => a - b);
  const percentile = (fraction) => times[Math.floor(times.length * fraction)];
  return {
    meanUs: times.reduce((a, b) => a + b, 0) / times.length,
    medianUs: percentile(0.5),
    p95Us: percentile(0.95),
    p99Us: percentile(0.99),
    overBudget: times.filter((elapsed) => elapsed > budgetUs).length,
  };
}

function measure(variants, bar) {
  const frame = Math.round((bar * 4 * 60 * sampleRate) / song.bpm);
  for (const { engine } of variants) engine.transport({ command: "play", frame });
  for (let i = 0; i < warmup; i++) for (const { engine } of variants) engine.process();
  const before = variants.map(({ engine }) => engine.memoryDiagnostics());
  const times = variants.map(() => []);
  const pcm = [];
  let peak = 0;
  for (let i = 0; i < blocks; i++) {
    // Rotate the first engine every block. Compare views before either process
    // call can overwrite its own previous output.
    for (let offset = 0; offset < variants.length; offset++) {
      const k = (i + offset) % variants.length;
      const { engine } = variants[k];
      const start = threadClock ? process.threadCpuUsage() : performance.now();
      pcm[k] = engine.process();
      if (threadClock) {
        const { user, system } = process.threadCpuUsage(start);
        times[k].push(user + system);
      } else {
        times[k].push((performance.now() - start) * 1000);
      }
    }
    for (let ch = 0; ch < 2; ch++) {
      const simd = pcm[0][ch],
        scalar = pcm[1][ch];
      assert.equal(simd.length, blockSize);
      assert.equal(scalar.length, blockSize);
      for (let f = 0; f < blockSize; f++) {
        const x = simd[f];
        if (!Number.isFinite(x) || x !== scalar[f]) {
          assert.fail(`PCM mismatch at bar ${bar}, block ${i}, channel ${ch}, frame ${f}: ${x} vs ${scalar[f]}`);
        }
        peak = Math.max(peak, Math.abs(x));
      }
    }
  }
  assert(peak > 0.01);
  const timing = {};
  for (const [i, { label, engine }] of variants.entries()) {
    assert.deepEqual(engine.memoryDiagnostics(), before[i]);
    timing[label] = { ...stats(times[i]), memoryBytes: before[i].bytes };
  }
  return { bar, frame, peak, equalValues: blocks * blockSize * 2, timing };
}

const variants = [];
try {
  variants.push(await load("simd", current));
  variants.push(await load("scalar", scalarPath));
  if (previousPath) variants.push(await load("previous", previousPath));
  assert.equal(new Set(variants.map(({ sha256 }) => sha256)).size, variants.length, "Expected distinct builds");
  const seen = new Set();
  for (const sample of snapshot.samples) {
    if (seen.has(sample.sha256)) continue;
    const bytes = await readFile(resolve(root, sample.assetUri));
    for (const { engine } of variants) {
      assert.equal(engine.importSample(bytes, sample.format).sha256, sample.sha256);
    }
    seen.add(sample.sha256);
  }
  for (const { engine } of variants) {
    const state = engine.compile(snapshot);
    assert.equal(state.sampleRate, sampleRate);
    assert.equal(state.blockSize, blockSize);
  }
  const report = {
    benchmark: "After the Horizon / scalar and SIMD128 Wasm playback",
    runtime: process.version,
    platform: process.platform,
    arch: process.arch,
    kernel: release(),
    cpu: cpus()[0]?.model,
    clock: threadClock ? "thread CPU" : "wall",
    builds: Object.fromEntries(variants.map(({ label, sha256 }) => [label, sha256])),
    samples: seen.size,
    sampleRate,
    blockSize,
    channels: 2,
    tracks: snapshot.tracks.length,
    bpm: song.bpm,
    warmup,
    blocks,
    budgetUs,
    profiles: bars.map((bar) => measure(variants, bar)),
  };
  console.log(JSON.stringify(report, null, 2));
} finally {
  for (const { engine } of variants) engine.dispose();
}
