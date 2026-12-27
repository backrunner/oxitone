// Verify local WAV/FLAC recording precision before any project-rate conversion.
// Input is an exported Oxitone song snapshot with resolved asset paths.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { cacheSample, inspectSample } from "../../packages/native/dist/index.js";

const path = process.argv[2] ?? "target/examples/after-the-horizon/after-the-horizon.snapshot.json";
const snapshot = JSON.parse(readFileSync(path, "utf8"));
assert(snapshot.samples.length > 0, "No recordings to inspect");

function decode(file, values) {
  const pcm = execFileSync(
    "ffmpeg",
    [
      "-v",
      "error",
      "-nostdin",
      "-protocol_whitelist",
      "file,pipe",
      "-i",
      file,
      "-map",
      "0:a:0",
      "-c:a",
      "pcm_f32le",
      "-f",
      "f32le",
      "pipe:1",
    ],
    { maxBuffer: values * 4 + 65536 },
  );
  assert.equal(pcm.length, values * 4);
  return new Float32Array(pcm.buffer, pcm.byteOffset, values);
}

function inspect(sample, cache) {
  const file = resolve(dirname(path), sample.assetUri);
  const info = inspectSample(file);
  assert(["flac", "wav"].includes(info.format));
  assert([1, 2].includes(info.sourceChannels));
  for (const key of ["format", "sampleRate", "channels", "frames", "sha256"]) {
    assert.equal(info[key], sample[key], `${key} mismatch for ${sample.id}`);
  }
  const probe = JSON.parse(
    execFileSync("ffprobe", [
      "-v",
      "error",
      "-protocol_whitelist",
      "file,pipe",
      "-select_streams",
      "a:0",
      "-show_entries",
      "stream=codec_name,sample_rate,channels,bits_per_sample,bits_per_raw_sample",
      "-of",
      "json",
      file,
    ]),
  ).streams[0];
  const bits = Number(probe.bits_per_raw_sample) || Number(probe.bits_per_sample);
  assert.equal(bits, info.sourceBitDepth);
  assert.equal(Number(probe.sample_rate), info.sampleRate);
  assert.equal(probe.channels, info.channels);
  const cached = cacheSample(file, cache);
  assert.equal(cached.sampleRate, info.sampleRate);
  assert.equal(cached.channels, info.channels);
  const count = Number(info.frames) * info.channels;
  const source = decode(file, count);
  const native = decode(cached.path, count);
  // All integer codes up to 24 bits are exactly representable in float32.
  // Wider integers and float recordings have no unambiguous pair of rails here.
  const integerRails = bits <= 24 && (probe.codec_name === "flac" || /^pcm_[su]/.test(probe.codec_name));
  const upper = 1 - 2 ** (1 - bits);
  const sums = new Float64Array(info.channels);
  const run = new Float64Array(info.channels);
  let peak = 0,
    railValues = 0,
    longestRun = 0,
    off16Grid = 0,
    nonzero = 0;
  for (let i = 0; i < count; i++) {
    const x = source[i];
    if (!Number.isFinite(x) || x !== native[i]) assert.fail(`PCM mismatch for ${sample.id} at sample ${i}`);
    if (x !== 0) nonzero++;
    if (!Number.isInteger(x * 32768)) off16Grid++;
    peak = Math.max(peak, Math.abs(x));
    const c = i % info.channels;
    sums[c] += x;
    if (integerRails && (x === -1 || x === upper)) {
      railValues++;
      run[c] = x === source[i - info.channels] ? run[c] + 1 : 1;
      longestRun = Math.max(longestRun, run[c]);
    } else {
      run[c] = 0;
    }
  }
  assert(peak > 0, `Silent recording ${sample.id}`);
  return {
    codec: probe.codec_name,
    bits,
    rate: info.sampleRate,
    channels: info.channels,
    peak,
    count,
    nonzero,
    off16Grid,
    railValues: integerRails ? railValues : null,
    longestRun: integerRails ? longestRun : null,
    maxAbsMean: Math.max(...sums.map(Math.abs)) / Number(info.frames),
  };
}

const cache = mkdtempSync(join(tmpdir(), "oxitone-source-audit-"));
try {
  const groups = new Map();
  const verified = new Set();
  const fullScale = [];
  for (const entry of snapshot.samples) {
    if (verified.has(entry.sha256)) continue;
    const { codec, bits, rate, channels, peak, count, nonzero, off16Grid, railValues, longestRun, maxAbsMean } =
      inspect(entry, cache);
    if (railValues > 0) fullScale.push({ id: entry.id, railValues, longestRun });
    const key = [codec, bits, rate, channels].join("/");
    const group = groups.get(key) ?? {
      codec,
      bits,
      rate,
      channels,
      files: 0,
      values: 0,
      nonzero: 0,
      off16Grid: 0,
      filesOff16Grid: 0,
      peak: 0,
      railValues: railValues === null ? null : 0,
      longestRun: longestRun === null ? null : 0,
      maxAbsMean: 0,
    };
    group.files++;
    group.values += count;
    group.nonzero += nonzero;
    group.off16Grid += off16Grid;
    if (off16Grid > 0) group.filesOff16Grid++;
    group.peak = Math.max(group.peak, peak);
    if (railValues !== null) {
      group.railValues += railValues;
      group.longestRun = Math.max(group.longestRun, longestRun);
    }
    group.maxAbsMean = Math.max(group.maxAbsMean, maxAbsMean);
    groups.set(key, group);
    verified.add(entry.sha256);
  }
  console.log(
    JSON.stringify(
      { projectRate: snapshot.sampleRate, files: verified.size, groups: [...groups.values()], fullScale },
      null,
      2,
    ),
  );
} finally {
  rmSync(cache, { recursive: true, force: true });
}
