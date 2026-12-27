// Compare complete stereo float masters after examples/offline/src/instruments/genre-bank.ts.
// There is no browser, AudioContext or hardware output in this check.
import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { WasmEngine } from "../../../packages/web/dist/wasm.js";

const performanceBank = process.argv.includes("--performance");
const essentials = process.argv.includes("--essentials");
const root = resolve(
  "target/examples",
  performanceBank ? "performance-bank" : essentials ? "packages/essentials" : "genre-bank",
);
const catalog = JSON.parse(await readFile(join(root, "catalog.json"), "utf8"));
const module = await WebAssembly.compile(await readFile("packages/web/dist/oxitone.wasm"));

function pcm(buffer) {
  const wav = Buffer.from(buffer);
  assert.equal(wav.toString("ascii", 0, 4), "RIFF");
  assert.equal(wav.readUInt16LE(20), 3);
  assert.equal(wav.readUInt16LE(22), 2);
  assert.equal(wav.readUInt32LE(24), 48000);
  assert.equal(wav.readUInt16LE(34), 32);
  assert.equal(wav.toString("ascii", 36, 40), "data");
  assert.equal(wav.readUInt32LE(40), wav.length - 44);
  return new Float32Array(wav.buffer, wav.byteOffset + 44, (wav.length - 44) / 4);
}

const results = [];
assert.equal(catalog.length, performanceBank ? 5 : essentials ? 16 : 154);
for (const { genre, id } of catalog) {
  const path = join(root, genre ?? "essentials", id);
  const snapshot = JSON.parse(await readFile(path + ".snapshot.json", "utf8"));
  const native = pcm(await readFile(path + ".wav"));
  const engine = await WasmEngine.create(module);
  try {
    engine.compile(snapshot);
    engine.transport({ command: "play", frame: 0 });
    const before = engine.memoryDiagnostics();
    for (let block = 0; block < 512; block++) engine.process();
    assert.deepEqual(engine.memoryDiagnostics(), before, id);
    const wasm = pcm(engine.renderWav({ frames: native.length / 2, bitDepth: "float32", dither: "none" }));
    assert.equal(wasm.length, native.length);
    let peak = 0,
      delta = 0,
      dc = 0,
      side = 0,
      mid = 0;
    for (let i = 0; i < native.length; i += 2) {
      const l = native[i],
        r = native[i + 1];
      peak = Math.max(peak, Math.abs(l), Math.abs(r));
      dc += l + r;
      side += (l - r) ** 2;
      mid += (l + r) ** 2;
      delta = Math.max(delta, Math.abs(l - wasm[i]), Math.abs(r - wasm[i + 1]));
    }
    const monoLossDb = 10 * Math.log10(mid / (mid + side));
    results.push({ genre, id, frames: native.length / 2, peak, delta, monoLossDb, dc: dc / native.length });
    console.log(id, delta, monoLossDb.toFixed(2), dc / native.length);
  } finally {
    engine.dispose();
  }
}
await writeFile(join(root, "parity.json"), JSON.stringify(results, null, 2) + "\n");
for (const { id, peak, delta, monoLossDb, dc } of results) {
  assert.ok(peak > 0.01 && peak < 1 && delta < 1e-5 && monoLossDb > -4 && Math.abs(dc) < 0.005, id);
}
