// High-rate tones exercise the part of the file that a 96 kHz intermediate
// cannot carry. Generate synthetic samples offline and compare both channels.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { writePcmFixture } from "./fixtures/pcm.mjs";
import { Project } from "../../packages/core/dist/index.js";
import { inspectSample, renderAudio } from "../../packages/native/dist/index.js";

const probes = [60_000, 54_000];

function source(rate, frames, { ffmpeg, file }) {
  const data = Buffer.alloc(frames * 8);
  for (let i = 0; i < frames; i++) {
    for (const [channel, hz] of probes.entries()) {
      const phase = (2 * Math.PI * i) / rate;
      const value = 0.21 * Math.sin(997 * phase) + 0.125 * Math.sin(hz * phase);
      data.writeFloatLE(value, i * 8 + channel * 4);
    }
  }
  const path = file(`high-${rate}.wav`);
  writePcmFixture(ffmpeg, path, rate, data);
  return path;
}

function probe(pcm, rate, channel) {
  const n = Math.floor(rate / 2);
  let real = 0;
  let imag = 0;
  for (let i = 0; i < n; i++) {
    const value = pcm[2 * (Math.floor(rate / 4) + i) + channel];
    const phase = (2 * Math.PI * i * probes[channel]) / rate;
    real += value * Math.cos(phase);
    imag += value * Math.sin(phase);
  }
  return (2 * Math.hypot(real, imag)) / n;
}

// Some versions of Core Audio can read STREAMINFO but return no PCM for a
// rate absent from the frame header. Verify the suggested WAV in that case.
function checkMacPlayback({ file, decode }, source, rate, reference) {
  const path = file("mac-lossless.wav");
  execFileSync("/usr/bin/afconvert", ["-f", "WAVE", "-d", "LEF32", source, path]);
  assert.equal(inspectSample(path).sampleRate, rate, source);
  const pcm = decode(path);
  assert.equal(pcm.length, reference.length, source);
  assert(
    pcm.every((v, i) => v === reference[i]),
    `Core Audio PCM differs for ${source} at ${rate} Hz`,
  );
}

export function checkLossless(options) {
  const { file, engine, decode, inspect } = options;
  const formats = [16, 24].flatMap((bitDepth) =>
    ["wav", "flac"].map((format) => ({
      format,
      bitDepth,
      dither: "none",
      path: file(`high-${bitDepth}.${format}`),
    })),
  );
  // 192001 Hz cannot be expressed in a FLAC frame header alone.
  for (const rate of [176400, 192000, 192001, 352800, 384000]) {
    const frames = rate + 37;
    const input = source(rate, frames, options);
    const info = inspectSample(input);
    const project = new Project({ sampleRate: rate, blockSize: 128, seed: 437 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
    project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
    const report = renderAudio(engine, project.snapshot(), {
      path: formats[0].path,
      end: { frames: String(frames) },
      tailSeconds: 0,
      formats,
    });
    assert.equal(report.files.length, formats.length);
    let reference;
    for (const [i, output] of report.files.entries()) {
      const target = formats[i];
      const metadata = inspect(output.path);
      assert.equal(metadata.format, target.format);
      assert.equal(metadata.sampleRate, rate);
      assert.equal(output.sampleRate, rate);
      assert.equal(metadata.sourceBitDepth, target.bitDepth);
      assert.equal(Number(metadata.frames), frames);
      const pcm = decode(output.path);
      assert.equal(pcm.length, frames * 2);
      if (target.format === "wav") {
        assert.equal(output.flacStreamableSubset, undefined);
        reference = pcm;
        continue;
      }
      assert.equal(output.flacStreamableSubset, rate !== 192001);
      if (process.platform === "darwin") {
        const source = output.flacStreamableSubset ? output.path : formats[i - 1].path;
        checkMacPlayback(options, source, rate, reference);
      }
      assert(
        pcm.every((v, k) => v === reference[k]),
        `lossless PCM differs at ${rate} Hz / ${target.bitDepth} bits`,
      );
      const peaks = probes.map((_, channel) => probe(pcm, rate, channel));
      assert(
        peaks.every((a) => a > 0.1 && a < 0.15),
        `missing high-frequency content at ${rate} Hz`,
      );
      console.log(JSON.stringify({ losslessRate: rate, bits: target.bitDepth, frames, probes, peaks }));
    }
  }
}
