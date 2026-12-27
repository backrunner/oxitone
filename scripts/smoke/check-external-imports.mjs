// External files catch assumptions shared by the engine's own encoder and importer.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { cacheSample } from "../../packages/native/dist/index.js";

function source(rate, { file, ffmpeg }) {
  // Deliberately stop between codec packets. Asymmetric tones make stereo
  // decorrelation and the two pulses expose leading and trailing alignment.
  const frames = rate + 37;
  const anchors = [0.2, 0.8].map((t) => Math.floor(rate * t));
  const data = Buffer.alloc(frames * 8);
  for (let i = 0; i < frames; i++) {
    const distance = Math.min(Math.abs(i - anchors[0]), Math.abs(i - anchors[1]));
    for (const channel of [0, 1]) {
      const hz = channel === 0 ? 998 : 1592;
      const sample =
        distance < 26
          ? 0.8 * Math.exp(-((distance / 3) ** 2))
          : 0.216734 * Math.sin((2 * Math.PI * i * hz) / rate + 0.825);
      data.writeFloatLE(sample, i * 8 + channel * 4);
    }
  }
  const path = file(`external-${rate}.wav`);
  ffmpeg(["-f", "f32le", "-ar", String(rate), "-ac", "2", "-i", "pipe:0", "-c:a", "pcm_f32le", path], data);
  return { path, frames, rate, anchors };
}

function peak(samples, channel, at) {
  let best = at;
  for (let i = at - 2000; i < at + 2000; i++) {
    if (samples[2 * i + channel] > samples[2 * best + channel]) best = i;
  }
  assert(samples[2 * best + channel] > 0.45);
  return best;
}

function check(input, name, args, { file, ffmpeg, decode, inspect }) {
  const { path, rate, frames, anchors } = input;
  const output = file(`external-${rate}-${name}`);
  if (args) {
    ffmpeg(["-i", path, ...args, output]);
  } else {
    // Some FFmpeg ALAC encoders cap the source depth at 24 bits.
    const wav = file(`apple-${rate}.wav`);
    ffmpeg(["-i", path, "-c:a", "pcm_s32le", wav]);
    execFileSync("/usr/bin/afconvert", [wav, output, "-f", "m4af", "-d", "alac"]);
  }
  const meta = JSON.parse(
    execFileSync("ffprobe", [
      "-v",
      "error",
      "-select_streams",
      "a:0",
      "-show_entries",
      "stream=codec_name,bits_per_raw_sample,sample_rate,channels",
      "-of",
      "json",
      output,
    ]),
  ).streams[0];
  const info = inspect(output);
  assert.equal(Number(meta.sample_rate), rate, name);
  assert.equal(info.sampleRate, rate);
  assert.equal(meta.channels, 2);
  assert.equal(info.channels, 2);
  assert.equal(Number(info.frames), frames, name);
  const cached = cacheSample(output, file("cache"));
  assert.equal(cached.provenance.sourceBitDepth, info.sourceBitDepth);
  const native = decode(cached.path);
  const independent = decode(output);
  assert.equal(native.length, frames * 2, name);
  const bits = Number(meta.bits_per_raw_sample) || undefined;
  if (meta.codec_name !== "aac") {
    assert.equal(bits, Number(name.match(/\d+/)[0]), `FFmpeg did not preserve the requested depth for ${name}`);
    assert.equal(info.sourceBitDepth, bits, name);
    assert.equal(independent.length, native.length, name);
    assert(
      independent.every((sample, i) => sample === native[i]),
      name,
    );
  } else {
    assert.equal(info.sourceBitDepth, undefined, name);
    // Older FFmpeg releases expose trailing padding. Compare the actual
    // transients and the known source length rather than inferring priming.
    for (const at of anchors) {
      for (const c of [0, 1]) {
        const decoded = peak(native, c, at);
        assert(Math.abs(decoded - at) <= 2, name);
        assert(Math.abs(decoded - peak(independent, c, at)) <= 1, name);
      }
    }
  }
  console.log(JSON.stringify({ external: name, codec: meta.codec_name, rate, frames, bits }));
}

function taggedAdts(input, { ffmpeg, file, inspect, decode }) {
  const path = file(`id3-${input.rate}.aac`);
  ffmpeg([
    "-i",
    input.path,
    "-c:a",
    "aac",
    "-b:a",
    "192k",
    "-f",
    "adts",
    "-write_id3v2",
    "1",
    "-metadata",
    "title=ADTS alignment",
    path,
  ]);
  assert.equal(readFileSync(path).subarray(0, 3).toString(), "ID3");
  const info = inspect(path);
  assert.equal(info.format, "aac");
  assert.equal(info.sampleRate, input.rate);
  const cached = cacheSample(path, file("cache"));
  const native = decode(cached.path);
  const independent = decode(path);
  assert.equal(native.length, independent.length);
  assert.equal(native.length, Number(info.frames) * 2);
  let power = 0,
    error = 0;
  for (let i = 0; i < native.length; i++) {
    power += independent[i] ** 2;
    error += (independent[i] - native[i]) ** 2;
  }
  assert(power > 0 && error / power < 1e-10);
  console.log(JSON.stringify({ external: "id3.aac", codec: "aac", rate: input.rate, frames: native.length / 2 }));
}

export function checkExternalImports(options) {
  for (const rate of [44100, 48000, 88200, 96000]) {
    const input = source(rate, options);
    taggedAdts(input, options);
    for (const bits of [16, 24, 32]) {
      const format = bits === 16 ? "s16" : "s32";
      check(
        input,
        `pcm${bits}.flac`,
        ["-c:a", "flac", "-sample_fmt", format, "-bits_per_raw_sample", String(bits), "-strict", "-2"],
        options,
      );
    }
    check(input, "lossless16.m4a", ["-c:a", "alac", "-sample_fmt", "s16p"], options);
    check(input, "lossless24.m4a", ["-c:a", "alac", "-sample_fmt", "s32p", "-bits_per_raw_sample", "24"], options);
    check(input, "lossless24.mp4", ["-c:a", "alac", "-sample_fmt", "s32p", "-movflags", "+faststart"], options);
    if (process.platform === "darwin") check(input, "apple32.m4a", undefined, options);
    const aac = ["-c:a", "aac", "-b:a", "192k"];
    check(input, "aac.m4a", [...aac, "-movie_timescale", String(rate)], options);
    check(input, "aac.mp4", [...aac, "-movie_timescale", String(rate), "-movflags", "+faststart"], options);
    check(input, "coarse.m4a", [...aac, "-movie_timescale", "1000"], options);
  }
}
