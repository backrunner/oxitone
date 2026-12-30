// Compare the complete decoding, sample preparation, playback and export paths.
// Both graphs run at a common clock even when the encoded source does not.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Project } from "../../packages/core/dist/index.js";
import { renderAudio } from "../../packages/native/dist/index.js";

const sampleRate = 48_000;
const tailFrames = 1024;
const headerBytes = 44;

// The byte store is keyed by content. A second valid ISO container label
// must leave both references usable, including on prepared-cache hits.
export function checkContainerLabels(wasm, bytes, info) {
  const format = info.format === "mp4" ? "m4a" : "mp4";
  const second = wasm.importSample(bytes, format);
  assert.deepEqual(second, { ...info, format });
  const project = new Project({ sampleRate, blockSize: 128, seed: 381 });
  for (const asset of [info, second]) {
    const ref = project.addSample({
      ...asset,
      frames: BigInt(asset.frames),
      assetUri: "memory:sample." + asset.format,
    });
    project.addTrack().use(project.addChannel()).sample(ref).at({ bar: 1 });
  }
  const snapshot = project.snapshot();
  const render = () => {
    wasm.compile(snapshot);
    return wasm.renderWav({ frames: 4096, bitDepth: "float32" });
  };
  const mixed = render();
  snapshot.samples[0].format = format;
  assert.deepEqual(render(), mixed);
  snapshot.samples[0].format = "aac";
  assert.throws(() => wasm.compile(snapshot), /sample metadata mismatch/);
}

export function compareRenderedImport({ engine, wasm, file }, input, info) {
  const frames = Math.round((Number(info.frames) * sampleRate) / info.sampleRate) + tailFrames;
  const project = new Project({ sampleRate, blockSize: 128, seed: 379 });
  const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
  project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
  const snapshot = project.snapshot();
  const path = file("native-comparison.wav");
  const report = renderAudio(engine, snapshot, {
    path,
    format: "wav",
    bitDepth: "float32",
    end: { frames: String(frames) },
    tailSeconds: 0,
  });
  assert(Number(report.graphLatencyFrames) < tailFrames, input);
  const native = readFileSync(path);
  wasm.compile(snapshot);
  const web = Buffer.from(wasm.renderWav({ frames, bitDepth: "float32" }));
  return compareFloatWav(native, web, frames, sampleRate, input);
}

export function compareFloatWav(native, web, frames, rate, input) {
  assert.equal(native.length, headerBytes + frames * 8, input);
  assert.equal(native.readUInt32LE(24), rate, input);
  assert.equal(native.readUInt16LE(20), 3, input);
  assert.equal(web.length, native.length, input);
  assert.deepEqual(web.subarray(0, headerBytes), native.subarray(0, headerBytes), input);

  let maxError = 0;
  let worstPowerRatio = 0;
  for (const channel of [0, 1]) {
    let power = 0;
    let residual = 0;
    for (let i = headerBytes + channel * 4; i < native.length; i += 8) {
      const value = native.readFloatLE(i);
      const difference = value - web.readFloatLE(i);
      power += value * value;
      residual += difference * difference;
      maxError = Math.max(maxError, Math.abs(difference));
    }
    assert(power > 0 && Number.isFinite(power), `missing or invalid channel ${channel} in ${input}`);
    worstPowerRatio = Math.max(worstPowerRatio, residual / power);
  }
  assert(maxError < 2e-5, `native/Wasm peak error ${maxError} in ${input}`);
  assert(worstPowerRatio < 1e-10, `native/Wasm residual ratio ${worstPowerRatio} in ${input}`);
  return { frames, maxError, worstPowerRatio };
}
