// The real gain fixture processes kSample32. Check the float64 file boundary,
// parameter timing inside a block and the silent tail using its stereo output.
import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { renderVst3Wav } from "../../packages/vst3/dist/index.js";
import { pcm } from "./vst3-project-audio.mjs";

function input(rate, frames) {
  const bytes = Buffer.alloc(44 + 16 * frames);
  bytes.write("RIFF");
  bytes.writeUInt32LE(bytes.length - 8, 4);
  bytes.write("WAVEfmt ", 8);
  bytes.writeUInt32LE(16, 16);
  bytes.writeUInt16LE(3, 20);
  bytes.writeUInt16LE(2, 22);
  bytes.writeUInt32LE(rate, 24);
  bytes.writeUInt32LE(rate * 16, 28);
  bytes.writeUInt16LE(16, 32);
  bytes.writeUInt16LE(64, 34);
  bytes.write("data", 36);
  bytes.writeUInt32LE(frames * 16, 40);
  for (let n = 0; n < frames; n++) {
    bytes.writeDoubleLE((n % 2 ? 1 : -1) * (1.25 + n / 10000), 44 + n * 16);
    bytes.writeDoubleLE((n + 1) * 2 ** -42, 52 + n * 16);
  }
  return bytes;
}

export async function verifyWavClocks(source, hostPath, root) {
  const gain = { ...source, classId: "6E33225254224A00AA69301AF3187983" };
  const results = [];
  for (const [sampleRate, blockSize] of [
    [44100, 64],
    [48000, 128],
    [88200, 256],
    [96000, 128],
    [176400, 64],
    [192000, 256],
  ]) {
    const frames = blockSize * 3 + 5;
    const tailFrames = 17;
    const change = blockSize + 3;
    const inputPath = join(root, sampleRate + "-input.wav");
    const path = join(root, sampleRate + "-output.wav");
    const bytes = input(sampleRate, frames);
    await writeFile(inputPath, bytes);
    const options = {
      path,
      inputPath,
      sampleRate,
      blockSize,
      frames,
      tailFrames,
      events: [
        { type: "parameter", parameterId: 0, frame: 0, value: 1 },
        { type: "parameter", parameterId: 0, frame: change, value: 0.5 },
      ],
    };
    const report = await renderVst3Wav(gain, options, { hostPath });
    const output = await pcm(path, sampleRate);
    assert.equal(output.length, 2 * (frames + tailFrames));
    assert.equal(report.frames, frames + tailFrames);
    for (const [i, actual] of output.entries()) {
      const expected = i < 2 * frames ? Math.fround(bytes.readDoubleLE(44 + 8 * i)) * (i < 2 * change ? 1 : 0.5) : 0;
      assert.equal(actual, expected, `sampleRate=${sampleRate} frame=${i >> 1} channel=${i % 2}`);
    }
    results.push({ sampleRate, blockSize, change, frames, tailFrames, peakError: 0 });
  }
  return results;
}
