// Keep the master response separate from each codec's choice of bandwidth.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { compareFloatWav } from "./check-render-parity.mjs";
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

// Use a whole number of cycles in the middle 100 ms, excluding both filter tails.
// Reference each channel to a sine with peak amplitude 0.25, including the stop band.
function centerLevel(samples, rate, channel) {
  let energy = 0;
  for (let i = rate / 20; i < (3 * rate) / 20; i++) {
    energy += samples[2 * i + channel] ** 2;
  }
  return 10 * Math.log10(energy / ((rate / 10) * (0.25 ** 2 / 2)));
}

function checkResampleTiers(from, to, { engine, wasm, file, ffmpeg, decode }) {
  const rightHz = from > to ? 23000 : 21500;
  const data = Buffer.alloc((from / 5) * 8);
  for (let i = 0; i < from / 5; i++) {
    data.writeFloatLE(0.25 * Math.sin((2 * Math.PI * 20000 * i) / from), 8 * i);
    data.writeFloatLE(0.25 * Math.sin((2 * Math.PI * rightHz * i) / from), 8 * i + 4);
  }
  const input = file(`tier-${from}.wav`);
  writePcmFixture(ffmpeg, input, from, data);
  const project = new Project({ sampleRate: to, blockSize: 128, seed: 142 });
  const info = inspectSample(input);
  const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
  project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
  const snapshot = project.snapshot();
  if (wasm) {
    assert.deepEqual(wasm.importSample(readFileSync(input), "wav"), info);
    wasm.compile(snapshot);
  }

  // Change quality on a single engine and snapshot to exercise cache invalidation.
  const renders = ["default", "64-sinc", "512-sinc", "256-sinc", "64-sinc"].map((tier, i) => {
    const path = file(`tier-${from}-${i}.wav`);
    const options = tier === "default" ? {} : { resampleQuality: tier };
    const report = renderAudio(engine, snapshot, {
      path,
      end: { frames: String(to / 5) },
      bitDepth: "float32",
      tailSeconds: 0,
      ...options,
    });
    assert.equal(report.files[0].sampleRate, to);
    const pcm = decode(path);
    assert.equal(pcm.length, (to / 5) * 2);
    const leftDb = centerLevel(pcm, to, 0);
    const rightDb = centerLevel(pcm, to, 1);
    const id = `${from}→${to} ${tier}`;
    if (wasm) {
      const web = Buffer.from(wasm.renderWav({ frames: to / 5, ...options }));
      compareFloatWav(readFileSync(path), web, to / 5, to, id);
    }
    // 20 kHz is inside the short filter’s transition band at 44.1 kHz.
    assert(Math.abs(leftDb) < (tier === "64-sinc" ? 8 : 0.01), `${id} 20 kHz: ${leftDb} dB`);
    if (from > to) assert(rightDb < -100, `${id} 23 kHz leakage: ${rightDb} dB`);
    else if (tier === "512-sinc") assert(Math.abs(rightDb) < 1, `${id} 21.5 kHz: ${rightDb} dB`);
    console.log(JSON.stringify({ tier, from, to, leftHz: 20000, rightHz, leftDb, rightDb }));
    return Buffer.from(pcm.buffer, pcm.byteOffset, pcm.byteLength);
  });
  assert(renders[0].equals(renders[3]), "default and 256-sinc PCM must match");
  assert(renders[1].equals(renders[4]), "returning to 64-sinc must restore its PCM");
  for (const [a, b] of [
    [1, 2],
    [1, 3],
    [2, 3],
  ]) {
    assert(!renders[a].equals(renders[b]), "tier selection ignored");
  }
}

// Test the adapter separately from sample preparation. The source and graph
// clocks match. Measure at the encoder input because codecs can discard this tone.
function checkEncoderTiers(rate, { engine, file, ffmpeg }) {
  const clock = rate / 2;
  const frames = rate / 5;
  const data = Buffer.alloc(frames * 8);
  const hz = clock * 0.485; // The 256-tap kernel's cutoff, between the other two.
  for (let i = 0; i < frames; i++) {
    const fade = Math.sin((Math.PI * i) / frames) ** 2;
    const x = 0.25 * fade * Math.sin((2 * Math.PI * hz * i) / rate);
    data.writeFloatLE(x, i * 8);
    data.writeFloatLE(-x, i * 8 + 4);
  }
  const input = file(`adapter-${rate}.wav`);
  writePcmFixture(ffmpeg, input, rate, data);
  const project = new Project({ sampleRate: rate, blockSize: 128, seed: 142 });
  const info = inspectSample(input);
  const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
  project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
  const snapshot = project.snapshot();
  const codecs = rate === 96_000 ? ["mp3"] : ["ogg"];
  if (rate === 96_000 && process.platform === "darwin") codecs.push("m4a", "aac");
  let master;
  const peaks = ["default", "64-sinc", "256-sinc", "512-sinc"].map((tier) => {
    const name = (format) => file(`adapter-${rate}-${tier}.${format}`);
    const { files } = renderAudio(engine, snapshot, {
      path: name("wav"),
      formats: ["wav", ...codecs].map((format) => ({ format, path: name(format) })),
      end: { frames: String(frames) },
      tailSeconds: 0,
      ...(tier === "default" ? {} : { resampleQuality: tier }),
    });
    assert.equal(files.length, 1 + codecs.length);
    const wav = readFileSync(files[0].path);
    master ??= wav;
    assert(wav.equals(master), "same-clock PCM must bypass rate conversion");
    assert.equal(files[0].sampleRate, rate);
    for (const out of files.slice(1)) {
      assert.equal(out.sampleRate, clock);
      assert.equal(inspectSample(out.path).sampleRate, clock);
      assert.equal(out.peakDbfs, files[1].peakDbfs);
    }
    return files[1].peakDbfs - files[0].peakDbfs;
  });
  console.log(JSON.stringify({ rate, clock, hz, codecs, adapterGainDb: peaks }));
  assert.equal(peaks[0], peaks[2], "default conversion must use 256-sinc");
  // DC-normalized Kaiser-sinc responses at 0.485 cycles per output frame.
  // This frequency is in the short kernel's transition band.
  for (const [i, expected] of [-41.065, -6.021, -0.004].entries()) {
    assert(Math.abs(peaks[i + 1] - expected) < 0.1, `${rate}→${clock}: ${peaks[i + 1]} dB vs ${expected} dB`);
  }
}

export function checkBandwidth(options) {
  checkResampleTiers(44100, 48000, options);
  checkResampleTiers(48000, 44100, options);
  checkEncoderTiers(96_000, options);
  checkEncoderTiers(384_000, options);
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
