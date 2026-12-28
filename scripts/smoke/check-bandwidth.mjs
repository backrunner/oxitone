// Keep the master response separate from each codec's choice of bandwidth.
import assert from "node:assert/strict";
import { writePcmFixture } from "./fixtures/pcm.mjs";
import { Project } from "../../packages/core/dist/index.js";
import { inspectSample, renderAudio } from "../../packages/native/dist/index.js";

// Even frequencies fit a whole number of periods in the center half second.
const frequencies = [
  20, 32, 64, 126, 250, 500, 1000, 2000, 4000, 8000, 10000, 12000, 14000, 16000, 17000, 18000, 19000, 20000,
];
const amplitude = 0.018;

function source(rate, { file, ffmpeg }) {
  const data = Buffer.alloc(rate * 8);
  for (let i = 0; i < rate; i++) {
    for (const c of [0, 1]) {
      // Different phases on each channel. Even a coherent sum stays below the limiter.
      const x = frequencies.reduce((total, f, k) => {
        const offset = (Math.PI * k * (k + 1 + c)) / frequencies.length;
        return total + amplitude * Math.sin((2 * Math.PI * i * f) / rate + offset);
      }, 0);
      data.writeFloatLE(x, i * 8 + c * 4);
    }
  }
  const path = file(`spectrum-${rate}.wav`);
  writePcmFixture(ffmpeg, path, rate, data);
  return path;
}

function amplitudes(pcm, rate) {
  const length = rate / 2;
  const start = Math.round((pcm.length / 2 - length) / 2);
  assert(start > 0);
  return frequencies.map((hz) => {
    const re = [0, 0],
      im = [0, 0];
    for (let n = 0; n < length; n++) {
      const phase = (2 * Math.PI * n * hz) / rate;
      const cos = Math.cos(phase),
        sin = Math.sin(phase);
      for (const c of [0, 1]) {
        const sample = pcm[2 * (start + n) + c];
        re[c] += cos * sample;
        im[c] += sin * sample;
      }
    }
    return re.map((v, c) => (2 * Math.hypot(v, im[c])) / length);
  });
}

function measure(rate, targets, options) {
  const { engine, file, decode } = options;
  const path = source(rate, options);
  const project = new Project({ sampleRate: rate, blockSize: 128, seed: 142 });
  const info = inspectSample(path);
  const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: path });
  project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
  const report = renderAudio(engine, project.snapshot(), {
    path: file(`out-${rate}.wav`),
    end: { frames: String(rate) },
    tailSeconds: 0,
    formats: targets.map((t, i) => ({ ...t, path: file(`band-${rate}-${i}.${t.format}`) })),
  });
  assert.equal(report.files.length, targets.length);
  const master = amplitudes(decode(report.files[0].path), rate);
  for (const [i, out] of report.files.entries()) {
    const target = targets[i];
    const clock = out.sampleRate;
    if (target.format === "flac") assert.equal(clock, rate);
    assert.equal(out.bitDepth, target.bitDepth);
    assert.equal(out.dither, target.bitDepth === "float32" ? "none" : target.bitDepth ? "tpdf" : undefined);
    const usesRate = ["mp3", "aac", "m4a"].includes(target.format) && target.quality === undefined;
    assert.equal(out.targetBitrateKbps, usesRate ? (target.bitrateKbps ?? 192) : undefined);
    const details = inspectSample(out.path);
    assert.equal(details.format, target.format);
    assert.equal(details.sampleRate, clock);
    const levels = i === 0 ? master : amplitudes(decode(out.path), clock);
    const deltas = levels.map((row, k) =>
      row.map((v, c) => {
        const reference = i === 0 ? amplitude : master[k][c];
        const db = 20 * Math.log10(Math.max(v / reference, 1e-10));
        // Encoders choose their own upper band. Report it without imposing a 20 kHz
        // requirement on a lossy delivery format.
        const limit = i === 0 ? 0.01 : target.format === "flac" ? 0.001 : frequencies[k] <= 14000 ? 0.75 : Infinity;
        assert(Number.isFinite(db) && Math.abs(db) < limit, `${out.path} ch${c} ${frequencies[k]} Hz: ${db} dB`);
        return Math.round(db * 1000) / 1000;
      }),
    );
    console.log(JSON.stringify({ bandwidth: target, rate, clock, deltas }));
  }
}

export function checkBandwidth(options) {
  const targets = [
    { format: "wav", bitDepth: "float32" },
    { format: "flac", bitDepth: 24 },
    { format: "mp3" },
    { format: "mp3", quality: 0 },
    { format: "mp3", bitrateKbps: 320 },
    { format: "ogg" },
    { format: "ogg", quality: 1 },
  ];
  if (process.platform === "darwin")
    targets.push(
      { format: "m4a" },
      { format: "m4a", bitrateKbps: 320 },
      { format: "aac" },
      { format: "aac", bitrateKbps: 320 },
    );
  console.log(JSON.stringify({ frequencies, amplitude, units: "dB", channels: ["left", "right"] }));
  for (const rate of [44100, 48000, 88200, 96000, 176400, 192000]) measure(rate, targets, options);
}
