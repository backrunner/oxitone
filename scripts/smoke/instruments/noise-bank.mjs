// Compare the native addon, independently packaged instrument and full Wasm build.
// Only the optional --simulated check starts a transport, always with a no-device sink.
import assert from "node:assert/strict";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Project, Pattern, applyPreset, createChannelPreset, noisePreset } from "../../../packages/core/dist/index.js";
import { WasmEngine } from "../../../packages/web/dist/wasm.js";

const root = resolve("target/examples/noise-bank");
const checks = resolve("target/noise-checks");
await mkdir(checks, { recursive: true });

function voices(count) {
  const project = new Project({ sampleRate: 48000, blockSize: 128, seed: 79 });
  project.setTempo(128);
  project.addTempoSegment({ startBeat: 4, bpm: 100 });
  const instrument = noisePreset("edmWhiteRiser", {
    sweep: { beats: 8 },
    drift: { rateHz: 1.2, cutoff: 6, pan: 0.25, level: 0.21 },
  });
  const channel = project.addChannel({ instrument, level: 0.24 });
  const notes = Array.from({ length: count }, (_, i) => ({ pitch: 52 + i, start: 0, duration: 8, velocity: 0.9 }));
  project
    .addTrack()
    .use(channel)
    .add(new Pattern({ lengthBeats: 8, notes }))
    .at({ bar: 1 });
  return project;
}

async function standalone() {
  const project = voices(3);
  const render = async (name) => {
    const path = join(checks, name + ".wav");
    const report = await project.renderWav({ path, bitDepth: "float32", dither: "none", end: { bar: 3 } });
    assert.ok(report.files[0].truePeakDbfs > -35);
    return readFile(path);
  };
  const native = await render("embedded");
  const channel = project.channels[0];
  const preset = createChannelPreset(channel);
  // Supply the same master protection in both engines for sample-by-sample comparison.
  for (const [dir, id] of [
    [root, "oxitone.noise"],
    [checks, "oxitone.limiter"],
  ]) {
    const entry = JSON.parse(await readFile(join(dir, "index.json"), "utf8")).plugins[id];
    const registered = project.registerOxp(
      { path: join(dir, id + ".oxp"), expectedOxpHash: entry.oxpSha256, expectedBinaryHash: entry.binarySha256 },
      { allowPlugins: "any", loadBuiltins: false },
    );
    assert.equal(registered.pluginId, id);
  }
  channel.instrument = noisePreset("monoWhiteUtility");
  await applyPreset(project, channel, preset);
  assert.ok(native.equals(await render("standalone")), "OXP preset samples differ from built-in");
  console.log("OXP parity", native.length, "bytes");
}

async function wasmParity() {
  const module = await WebAssembly.compile(await readFile("packages/web/dist/oxitone.wasm"));
  const catalog = JSON.parse(await readFile(join(root, "catalog.json"), "utf8"));
  assert.equal(catalog.length, 15);
  const results = [];
  for (const { id } of catalog) {
    const base = join(root, id);
    const snapshot = JSON.parse(await readFile(base + ".snapshot.json", "utf8"));
    const native = await readFile(base + ".wav");
    assert.equal(native.toString("ascii", 36, 40), "data");
    assert.equal(native.readUInt16LE(20), 3);
    assert.equal(native.readUInt16LE(22), 2);
    const frames = (native.length - 44) / 8;
    const engine = await WasmEngine.create(module);
    try {
      engine.compile(snapshot);
      const wasm = Buffer.from(engine.renderWav({ frames, bitDepth: "float32", dither: "none" }));
      assert.equal(wasm.length, native.length);
      let delta = 0,
        sum = 0,
        mid = 0,
        side = 0;
      for (let i = 44; i < native.length; i += 8) {
        const l = native.readFloatLE(i),
          r = native.readFloatLE(i + 4);
        sum += l + r;
        mid += (l + r) ** 2;
        side += (l - r) ** 2;
        delta = Math.max(delta, Math.abs(l - wasm.readFloatLE(i)), Math.abs(r - wasm.readFloatLE(i + 4)));
      }
      const dc = sum / (frames * 2);
      const monoLossDb = 10 * Math.log10(mid / (mid + side));
      results.push({ id, frames, delta, dc, monoLossDb });
      console.log(id, delta, dc.toFixed(6), monoLossDb.toFixed(2));
    } finally {
      engine.dispose();
    }
  }
  await writeFile(join(checks, "parity.json"), JSON.stringify(results, null, 2) + "\n");
  for (const { id, delta, dc, monoLossDb } of results)
    assert.ok(delta < 1e-5 && Math.abs(dc) < 0.005 && monoLossDb > -4, id);
}

async function simulated() {
  const session = await voices(8).compile({ audioBackend: "simulated", renderAheadBlocks: 4 });
  try {
    await session.play(undefined, { startFrame: 0, endFrame: 205200 });
    await new Promise((resolve) => setTimeout(resolve, 10000));
    const report = await session.diagnostics();
    await writeFile(join(checks, "simulated.json"), JSON.stringify(report, null, 2) + "\n");
    console.log(report);
    assert.ok(report.blocks > 0 && !report.nanBlocks && !report.xruns && !report.deadlineMisses);
  } finally {
    await session.dispose();
  }
}

if (process.argv.includes("--simulated")) await simulated();
else {
  await standalone();
  await wasmParity();
}
