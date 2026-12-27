// Position a separate impulse on every speaker so a valid frame count and
// matching stereo RMS cannot conceal a permutation or an incorrect LFE gain.
import assert from "node:assert/strict";
import { writePcmFixture } from "./fixtures/pcm.mjs";
import { cacheSample } from "../../packages/native/dist/index.js";

const f = Math.SQRT1_2;
const left = [1, 0],
  right = [0, 1],
  center = [f, f],
  lfe = [0.5, 0.5];
const surroundLeft = [f, 0],
  surroundRight = [0, f];
const front = [left, right, center, lfe];
const pair = [surroundLeft, surroundRight];
const layouts = {
  2.1: [left, right, lfe],
  quad: [left, right, ...pair],
  "4.0": [left, right, center, center],
  5.1: [...front, ...pair],
  6.1: [...front, center, ...pair],
  "6.1(back)": [...front, ...pair, center],
  7.1: [...front, ...pair, ...pair],
  "7.1(wide)": [...front, ...pair, ...pair],
};

function check(layout, extension, codec, { ffmpeg, inspect, file, decode }) {
  const gains = layouts[layout];
  const channels = gains.length;
  const frames = 4096;
  const data = Buffer.alloc(frames * channels * 4);
  const expected = new Float32Array(frames * 2);
  for (const [index, [l, r]] of gains.entries()) {
    const at = 128 * (index + 1);
    data.writeFloatLE(0.5, 4 * (at * channels + index));
    expected[at * 2] = l * 0.5;
    expected[at * 2 + 1] = r * 0.5;
  }

  const path = file(`impulses-${layout}.${extension}`);
  writePcmFixture(ffmpeg, path, 48_000, data, layout, codec);
  const info = inspect(path);
  assert.equal(info.sourceChannels, channels, path);
  assert.equal(info.channels, 2, path);
  assert.equal(info.channelLayoutAction, "downmixed-to-stereo", path);
  assert.equal(Number(info.frames), frames, path);
  const source = decode(path);
  assert.equal(source.length, frames * channels, path);
  assert(
    source.every((value, i) => value === data.readFloatLE(i * 4)),
    "encoder changed the input planes: " + path,
  );
  const folded = decode(cacheSample(path, file("cache")).path);
  assert.equal(folded.length, frames * 2, path);
  assert(
    folded.every((value, i) => value === expected[i]),
    "wrong stereo gains: " + path,
  );
  console.log(JSON.stringify({ layout, codec, channels, frames }));
}

export function checkChannelLayouts(options) {
  for (const layout of ["2.1", "quad", "4.0", "5.1", "6.1", "7.1"]) {
    check(layout, "wav", "pcm_s24le", options);
    check(layout, "aiff", "pcm_s24be", options);
    check(layout, "flac", "flac", options);
  }
  // FFmpeg ALAC accepts a specific set of layouts. Other choices can
  // trigger its own conversion before the file even reaches the importer.
  for (const layout of ["5.1", "6.1(back)", "7.1(wide)"]) {
    check(layout, "m4a", "alac", options);
  }
}
