// Offline only. Cross-check native files with a second decoder and measure
// the two channels independently. No AudioContext or playback transport.
import assert from "node:assert/strict";
import { writePcmFixture } from "./fixtures/pcm.mjs";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Project } from "../../packages/core/dist/index.js";
import { cacheSample, createEngine, dispose, inspectSample, renderAudio } from "../../packages/native/dist/index.js";
import { checkBandwidth } from "./check-bandwidth.mjs";
import { checkChannelLayouts } from "./check-channel-layouts.mjs";
import { checkCodecLengths } from "./check-codec-lengths.mjs";
import { checkExternalImports } from "./check-external-imports.mjs";
import { checkLossless } from "./check-lossless.mjs";
import { checkContainerLabels, compareRenderedImport } from "./check-render-parity.mjs";
import { checkVorbis } from "./check-vorbis.mjs";

let wasm;
if (process.env.OXITONE_TEST_WASM === "1") {
  const { WasmEngine } = await import("../../packages/web/dist/index.js");
  wasm = await WasmEngine.create(readFileSync(new URL("../../packages/web/dist/oxitone.wasm", import.meta.url)));
}
const validated = new Set();
let checkedImports = 0;
function inspectMetadata(path) {
  const info = inspectSample(path);
  if (wasm) {
    const bytes = readFileSync(path);
    assert.deepEqual(wasm.importSample(bytes, info.format), info, path);
    if (!validated.has(info.format) && ["m4a", "mp4", "mp3", "aac", "ogg"].includes(info.format)) {
      const wrong = info.format === "mp3" ? "aac" : "mp3";
      assert.throws(() => wasm.importSample(bytes, wrong), /does not match audio container/);
      if (info.format === "ogg") assert.throws(() => wasm.importSample(bytes.subarray(0, -1), "ogg"));
      if (info.format === "m4a" || info.format === "mp4") checkContainerLabels(wasm, bytes, info);
      validated.add(info.format);
    }
    checkedImports++;
  }
  return info;
}

const renders = [];
function inspect(path) {
  const info = inspectMetadata(path);
  if (wasm) renders.push(compareRenderedImport({ engine, wasm, file }, path, info));
  return info;
}

const sourceRate = 44_100;
const frequencies = [998, 1592];
const dir = mkdtempSync(join(tmpdir(), "oxitone-audio-"));
const file = (name) => join(dir, name);
const db = (ratio) => 20 * Math.log10(Math.max(ratio, 1e-10));
const round = (n) => Math.round(n * 1000) / 1000;
const ffmpeg = (args) =>
  execFileSync("ffmpeg", ["-v", "error", "-nostdin", ...args], {
    timeout: 60_000,
    killSignal: "SIGKILL",
    maxBuffer: 16 << 20,
  });
function source() {
  const data = Buffer.alloc(sourceRate * 8);
  for (let i = 0; i < sourceRate; i++) {
    for (const [c, hz] of frequencies.entries()) {
      const nearest = Math.min(Math.abs(i - sourceRate / 10), Math.abs(i - (9 * sourceRate) / 10));
      // The two symmetric pulses give an absolute position and a clock interval.
      const sample =
        nearest < 32 ? 0.8 * Math.exp(-((nearest / 3) ** 2)) : 0.25 * Math.sin((2 * Math.PI * i * hz) / sourceRate);
      data.writeFloatLE(sample, 8 * i + 4 * c);
    }
  }
  const path = file("input.wav");
  writePcmFixture(ffmpeg, path, sourceRate, data);
  return path;
}

function decode(path, inputFormat) {
  const demuxer = inputFormat ? ["-f", inputFormat] : [];
  const raw = ffmpeg([...demuxer, "-i", path, "-map", "0:a:0", "-f", "f32le", "-c:a", "pcm_f32le", "pipe:1"]);
  assert.equal(raw.length % 8, 0);
  const samples = new Float32Array(raw.buffer, raw.byteOffset, raw.length / 4);
  assert(samples.every(Number.isFinite), path);
  return samples;
}

// An integer number of cycles in the middle half second. Measure the
// fundamental irrespective of codec delay, and leakage at the other tone.
function measure(samples, rate, channel) {
  const length = rate / 2;
  const first = Math.floor((samples.length / 2 - length) / 2);
  assert(first > 0);
  const tone = (hz) => {
    let real = 0,
      imag = 0;
    for (let n = 0; n < length; n++) {
      const phase = (2 * Math.PI * n * hz) / rate;
      const x = samples[2 * (first + n) + channel];
      real += x * Math.cos(phase);
      imag += x * Math.sin(phase);
    }
    return (2 * Math.hypot(real, imag)) / length;
  };
  const amplitude = tone(frequencies[channel]);
  return { amplitude, isolation: -db(tone(frequencies[1 - channel]) / amplitude) };
}

function markers(samples, rate, channel) {
  return [rate / 10, (9 * rate) / 10].map((frame) => {
    let best = frame;
    const radius = Math.floor(rate / 12);
    for (let i = frame - radius; i < frame + radius; i++) {
      if (samples[2 * i + channel] > samples[2 * best + channel]) best = i;
    }
    return best - frame;
  });
}

// Compare the actual integer grid to the unquantized output of the same
// graph. A rate conversion would introduce filter error, so exclude it.
function quantization(samples, master, bits) {
  assert.equal(samples.length, master.length);
  const scale = 2 ** (bits - 1);
  let sum = 0,
    squared = 0,
    peak = 0;
  for (let i = 0; i < samples.length; i++) {
    assert(Number.isInteger(samples[i] * scale));
    const error = (samples[i] - master[i]) * scale;
    sum += error;
    squared += error * error;
    peak = Math.max(peak, Math.abs(error));
  }
  const rms = Math.sqrt(squared / samples.length);
  const mean = sum / samples.length;
  // Unshaped TPDF plus nearest rounding has RMS 0.5 LSB and a 1.5 LSB bound.
  assert(peak <= 1.5, `PCM${bits} peak error ${peak} LSB`);
  assert(Math.abs(mean) < 0.02, `PCM${bits} DC error ${mean} LSB`);
  assert(Math.abs(rms - 0.5) < 0.04, `PCM${bits} TPDF RMS error ${rms} LSB`);
  return { rmsLsb: round(rms), peakLsb: round(peak), meanLsb: round(mean), rmsDbfs: round(db(rms / scale)) };
}

function check(path, rate, expected = [0.25, 0.25], masterDelay = 0, master) {
  const details = JSON.parse(
    execFileSync("ffprobe", [
      "-v",
      "error",
      "-select_streams",
      "a:0",
      "-show_entries",
      "stream=sample_rate,channels,codec_name,bits_per_sample,bits_per_raw_sample",
      "-of",
      "json",
      path,
    ]),
  ).streams[0];
  const info = inspect(path);
  const cached = cacheSample(path, file("cache"));
  for (const stream of [details, info, cached]) {
    assert.equal(Number(stream.sample_rate ?? stream.sampleRate), rate, path);
    assert.equal(stream.channels, 2, path);
  }
  const native = decode(cached.path);
  const independent = decode(path);
  const lossless = ["wav", "flac", "aiff"].includes(info.format);
  if (lossless) {
    const depth = Number(details.bits_per_raw_sample) || Number(details.bits_per_sample);
    assert.equal(depth, info.sourceBitDepth, "bit depth in " + path);
    assert.equal(independent.length, native.length, path);
    assert(
      independent.every((x, i) => x === native[i]),
      "PCM mismatch in " + path,
    );
  }
  assert.equal(native.length / 2, Number(info.frames));
  const adts = info.format === "aac";
  const error = [],
    offsets = [],
    separation = [];
  for (const pcm of [native, independent]) {
    const padding = pcm.length / 2 - rate;
    assert(adts ? padding >= 0 && padding <= 4096 : padding === 0, "unexpected frame count in " + path);
    for (let c = 0; c < 2; c++) {
      const { amplitude, isolation } = measure(pcm, rate, c);
      offsets.push(...markers(pcm, rate, c).map((n) => n - Math.round(masterDelay * rate)));
      error.push(Math.abs(db(amplitude / expected[c])));
      separation.push(isolation);
    }
  }
  const result = {
    format: info.format,
    codec: details.codec_name,
    rate,
    bits: info.sourceBitDepth,
    frames: native.length / 2,
    ffmpegFrames: independent.length / 2,
    masterDelayFrames: Math.round(masterDelay * rate),
    delayFrames: [Math.min(...offsets), Math.max(...offsets)],
    levelErrorDb: round(Math.max(...error)),
    isolationDb: round(Math.min(...separation)),
    quantization: master ? quantization(independent, master, info.sourceBitDepth) : undefined,
  };
  console.log(JSON.stringify(result));
  assert(result.levelErrorDb < (lossless ? 0.01 : 0.5), path);
  assert(result.isolationDb > (lossless ? 95 : 60), path);
  assert(Math.max(...offsets) - Math.min(...offsets) <= 2, "marker drift in " + path);
  assert(
    offsets.every((n) => (adts ? n >= 0 && n <= 4096 : Math.abs(n) <= 2)),
    "unexpected delay in " + path,
  );
}

function render(engine, input, rate) {
  const project = new Project({ sampleRate: rate, blockSize: 128, seed: 142 });
  const info = inspectSample(input);
  const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
  project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
  const formats = [
    { format: "wav", bitDepth: "float32" },
    { format: "wav", bitDepth: 24 },
    { format: "wav", bitDepth: 16 },
    { format: "flac", bitDepth: 24 },
    { format: "flac", bitDepth: 16 },
    { format: "mp3" },
    { format: "ogg" },
  ];
  if (process.platform === "darwin") formats.push({ format: "m4a" }, { format: "aac" });
  const report = renderAudio(engine, project.snapshot(), {
    path: file("render.wav"),
    end: { frames: String(rate) },
    tailSeconds: 0,
    formats: formats.map((target, i) => ({ ...target, path: file(rate + "-" + i + "." + target.format) })),
  });
  assert.equal(report.files.length, formats.length);
  const master = decode(report.files[0].path);
  const reference = frequencies.map((_, c) => measure(master, rate, c).amplitude);
  assert(reference.every((a) => a > 0.01 && a < 0.8));
  const delay = Number(report.graphLatencyFrames) / rate;
  assert.equal(markers(master, rate, 0)[0], Number(report.graphLatencyFrames), "master latency at " + rate);
  const family = rate % 44100 === 0 ? 44100 : 48000;
  const inputLevels = new Map();
  for (const [index, output] of report.files.entries()) {
    const { format, bitDepth } = formats[index];
    const ceiling = { wav: rate, flac: rate, ogg: 192000 }[format] ?? family;
    const targetRate = Math.min(rate, ceiling);
    assert.equal(output.sampleRate, targetRate);
    // The file meters see the same PCM before quantization and encoding.
    const levels = [output.peakDbfs, output.truePeakDbfs, output.integratedLufs];
    assert.ok(levels.every(Number.isFinite));
    if (inputLevels.has(targetRate)) assert.deepEqual(levels, inputLevels.get(targetRate));
    else inputLevels.set(targetRate, levels);
    if (bitDepth) assert.equal(inspectSample(output.path).sourceBitDepth, bitDepth === "float32" ? 32 : bitDepth);
    const compareBits = typeof bitDepth === "number" && targetRate === rate;
    check(output.path, targetRate, reference, delay, compareBits ? master : undefined);
  }
}

const engine = createEngine({ audioBackend: "simulated" });
try {
  const input = source();
  check(input, sourceRate);
  for (const codec of ["pcm_s16be", "pcm_s24be", "pcm_s32be", "pcm_f32be", "pcm_f64be"]) {
    const path = file(codec + ".aiff");
    ffmpeg(["-i", input, "-c:a", codec, path]);
    check(path, sourceRate);
  }
  for (const rate of [44100, 48000, 88200, 96000, 176400, 192000]) render(engine, input, rate);
  checkVorbis({ engine, input, file, decode, frequencies });
  checkBandwidth({ engine, ffmpeg, file, decode });
  checkExternalImports({ ffmpeg, file, decode, inspect });
  checkChannelLayouts({ ffmpeg, file, decode, inspect });
  checkLossless({ engine, ffmpeg, file, decode });
  if (process.env.OXITONE_TEST_LENGTHS === "1")
    checkCodecLengths({ engine, input, inspect: inspectMetadata, file, decode });
  if (wasm) {
    assert(
      validated.has("mp3") &&
        validated.has("ogg") &&
        validated.has("aac") &&
        validated.has("m4a") &&
        validated.has("mp4"),
    );
    console.log(
      JSON.stringify({
        wasmImports: checkedImports,
        mismatchesRejected: [...validated].sort(),
        renderedFiles: renders.length,
        renderedFrames: renders.reduce((total, r) => total + r.frames, 0),
        maxError: Math.max(...renders.map((r) => r.maxError)),
        worstPowerRatio: Math.max(...renders.map((r) => r.worstPowerRatio)),
      }),
    );
  }
} finally {
  wasm?.dispose();
  dispose(engine);
  rmSync(dir, { recursive: true, force: true });
}
