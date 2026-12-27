// Compare the complete decoding, sample preparation, playback and export paths.
// Both graphs run at a common clock even when the encoded source does not.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Project } from "../../packages/core/dist/index.js";
import { renderAudio } from "../../packages/native/dist/index.js";

const sampleRate = 48_000;
const tailFrames = 1024;
const headerBytes = 44;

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
  assert.equal(native.length, headerBytes + frames * 8, input);
  assert.equal(native.readUInt32LE(24), sampleRate, input);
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
