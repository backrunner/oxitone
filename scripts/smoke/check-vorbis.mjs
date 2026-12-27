// Regression probes for sparse Vorbis pages and independent, low-rate stereo tones.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { Project } from "../../packages/core/dist/index.js";
import { cacheSample, encodeOggVorbis, inspectSample, renderAudio } from "../../packages/native/dist/index.js";

const db = (v) => 20 * Math.log10(Math.max(v, 1e-10));

function measure(samples, rate, channel, frequencies) {
  // A Hann window avoids leakage at clocks with an odd number of frames per second.
  const length = Math.floor(rate / 2);
  function amplitude(hz) {
    let re = 0,
      im = 0;
    for (let i = 0; i < length; i++) {
      const w = 1 - Math.cos((2 * Math.PI * i) / length);
      const x = w * samples[2 * (i + Math.floor(rate / 4)) + channel];
      const angle = (2 * Math.PI * i * hz) / rate;
      re += x * Math.cos(angle);
      im += x * Math.sin(angle);
    }
    return (2 * Math.hypot(re, im)) / length;
  }
  const main = amplitude(frequencies[channel]);
  const isolation = -db(amplitude(frequencies[1 - channel]) / main);
  const markers = [0.1, 0.9].map((part) => {
    const mid = Math.round(part * rate);
    const radius = Math.floor(rate / 12);
    let best = mid;
    for (let i = mid - radius; i < mid + radius; i++) {
      if (samples[2 * i + channel] > samples[2 * best + channel]) best = i;
    }
    return best;
  });
  return { main, isolation, markers };
}

function checkFile(path, rate, master, { decode, file, frequencies }) {
  const info = inspectSample(path);
  assert.equal(info.format, "ogg");
  assert.equal(info.sampleRate, rate);
  assert.equal(info.channels, 2);
  assert.equal(Number(info.frames), rate);
  const cache = cacheSample(path, file("cache"));
  let levelErrorDb = 0,
    minIsolationDb = Infinity,
    maxOffset = 0;
  for (const samples of [decode(path), decode(cache.path)]) {
    assert.equal(samples.length, 2 * rate, path);
    assert(
      samples.every((v) => Math.abs(v) < 1),
      path,
    );
    for (const c of [0, 1]) {
      const ref = measure(master, rate, c, frequencies);
      assert(ref.main > 0.1);
      const { main, isolation, markers } = measure(samples, rate, c, frequencies);
      levelErrorDb = Math.max(levelErrorDb, Math.abs(db(main / ref.main)));
      minIsolationDb = Math.min(minIsolationDb, isolation);
      for (const [i, frame] of markers.entries()) {
        maxOffset = Math.max(maxOffset, Math.abs(frame - ref.markers[i]));
      }
    }
  }
  console.log(
    JSON.stringify({
      vorbis: path.endsWith("range.ogg") ? "range" : "render",
      rate,
      levelErrorDb,
      minIsolationDb,
      maxOffset,
    }),
  );
  assert(levelErrorDb < 0.5, path);
  // Low-rate stereo coupling is lossy. The standard-rate probe independently requires >60 dB.
  assert(minIsolationDb > 38, path);
  assert(maxOffset <= 2, path);
}

function checkTiny(path, rate, { decode, file }) {
  for (const frames of [1, 127, 128, 129, 255, 256, 257, 1025]) {
    const output = file(`tiny-${rate}-${frames}.ogg`);
    const result = encodeOggVorbis({ path, output, startFrame: 501, frames });
    assert.equal(result.encoder, "oxivorbis");
    assert.equal(Number(result.frames), frames);
    assert.equal(Number(inspectSample(output).frames), frames, output);
    assert.equal(decode(output).length, 2 * frames, output);
  }
}

export function checkVorbis(options) {
  const { engine, input, file, decode } = options;
  const info = inspectSample(input);
  for (const rate of [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 192000]) {
    const project = new Project({ sampleRate: rate, blockSize: 128, seed: 142 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
    project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
    const path = file(`vorbis-${rate}.wav`);
    const rendered = file(`vorbis-${rate}-render.ogg`);
    const output = file(`vorbis-${rate}-range.ogg`);
    const report = renderAudio(engine, project.snapshot(), {
      path,
      end: { frames: String(rate) },
      tailSeconds: 0,
      formats: [
        { path, format: "wav", bitDepth: "float32" },
        { path: rendered, format: "ogg" },
      ],
    });
    assert.deepEqual(
      report.files.map((item) => item.sampleRate),
      [rate, rate],
    );
    const encoded = encodeOggVorbis({ path, output });
    assert.equal(encoded.sampleRate, rate);
    assert.equal(encoded.encoder, "oxivorbis");
    const sha = createHash("sha256").update(readFileSync(output)).digest("hex");
    assert.equal(encoded.sha256, sha);
    const master = decode(path);
    for (const target of [rendered, output]) checkFile(target, rate, master, options);
    if (rate === 8000 || rate === 48000) checkTiny(path, rate, options);
  }
}
