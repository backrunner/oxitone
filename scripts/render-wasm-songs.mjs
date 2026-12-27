import assert from "node:assert/strict";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { platform, arch, cpus } from "node:os";
import { WasmEngine } from "../packages/web/dist/wasm.js";
import { midiSnapshot } from "../examples/after-the-horizon/dist/export/midi-export.js";

const root = resolve("target/examples/after-the-horizon"),
  out = resolve("target/examples/wasm");
await mkdir(out, { recursive: true });
const module = await WebAssembly.compile(await readFile("packages/web/dist/oxitone.wasm"));
const nativeReport = JSON.parse(await readFile(resolve(root, "report.json"), "utf8"));
const report = {
  runtime: process.version,
  platform: platform(),
  arch: arch(),
  cpu: cpus()[0]?.model,
  imports: WebAssembly.Module.imports(module),
  songs: [],
};
function profileBar(engine, state, song, bar) {
  assert(Number.isInteger(bar) && bar >= 0 && bar < song.bars, `Invalid profile bar ${bar}`);
  engine.transport({ command: "play", frame: Math.round(((bar * 4 * 60) / song.bpm) * state.sampleRate) });
  for (let i = 0; i < 200; i++) engine.process();
  const memoryBefore = engine.memoryDiagnostics();
  const wall = [],
    cpu = [];
  let peak = 0;
  for (let i = 0; i < 4000; i++) {
    const cpuStart = process.threadCpuUsage?.();
    const start = performance.now();
    const pcm = engine.process();
    wall.push(performance.now() - start);
    if (cpuStart) {
      const { user, system } = process.threadCpuUsage(cpuStart);
      cpu.push((user + system) / 1000);
    }
    for (const channel of pcm)
      for (const value of channel) {
        assert(Number.isFinite(value));
        peak = Math.max(peak, Math.abs(value));
      }
  }
  const memoryAfter = engine.memoryDiagnostics();
  assert(peak > 0.01);
  assert.deepEqual(memoryAfter, memoryBefore);
  const budgetMs = (1000 * state.blockSize) / state.sampleRate;
  function stats(values) {
    values.sort((a, b) => a - b);
    return {
      meanMs: values.reduce((a, b) => a + b, 0) / values.length,
      p95Ms: values[Math.floor(values.length * 0.95)],
      p99Ms: values[Math.floor(values.length * 0.99)],
      overBudget: values.filter((t) => t > budgetMs).length,
    };
  }
  return {
    bar,
    budgetMs,
    processBlocks: wall.length,
    wall: stats(wall),
    threadCpu: cpu.length ? stats(cpu) : null,
    memoryBefore,
    memoryAfter,
  };
}

// These are Oxitone's own interleaved stereo PCM24 files. An encoder format
// change must fail here before we interpret bytes using the fixed sample stride.
function assertPcm24(wav, frames, rate) {
  const b = Buffer.from(wav.buffer, wav.byteOffset, wav.byteLength);
  assert.equal(b.length, 44 + frames * 6);
  assert.equal(b.toString("ascii", 0, 4), "RIFF");
  assert.equal(b.readUInt32LE(4), b.length - 8);
  assert.equal(b.toString("ascii", 8, 16), "WAVEfmt ");
  assert.equal(b.readUInt32LE(16), 16);
  assert.equal(b.readUInt16LE(20), 1);
  assert.equal(b.readUInt16LE(22), 2);
  assert.equal(b.readUInt32LE(24), rate);
  assert.equal(b.readUInt32LE(28), rate * 6);
  assert.equal(b.readUInt16LE(32), 6);
  assert.equal(b.readUInt16LE(34), 24);
  assert.equal(b.toString("ascii", 36, 40), "data");
  assert.equal(b.readUInt32LE(40), frames * 6);
}

for (const song of nativeReport.songs) {
  const snapshot = JSON.parse(await readFile(resolve(root, song.slug + ".snapshot.json"), "utf8"));
  const engine = await WasmEngine.create(module);
  try {
    const seen = new Set();
    for (const sample of snapshot.samples) {
      if (seen.has(sample.sha256)) continue;
      const info = engine.importSample(await readFile(sample.assetUri), sample.format);
      for (const key of ["sha256", "format", "sampleRate", "frames", "channels"]) {
        assert.equal(info[key], sample[key], `${key} mismatch for ${sample.id}`);
      }
      seen.add(sample.sha256);
    }
    const state = engine.compile(snapshot),
      frames = Math.round(song.durationSeconds * state.sampleRate);
    // Exercise the first full drop and include the C ABI drum path.
    const dropStartBar = song.sections.find(([name]) => /drop/i.test(name))?.[1] ?? 0;
    const bars = [dropStartBar, ...(process.env.OXITONE_WASM_PROFILE_BARS?.split(",").map(Number) ?? [])];
    const profiles = [...new Set(bars)].map((bar) => profileBar(engine, state, song, bar));
    const [first] = profiles;
    const start = performance.now(),
      wav = engine.renderWav({ frames, bitDepth: 24, dither: "tpdf" });
    const renderSeconds = (performance.now() - start) / 1000;
    await writeFile(resolve(out, song.slug + ".wav"), wav);
    const native = await readFile(resolve(root, song.slug + ".wav"));
    assertPcm24(wav, frames, state.sampleRate);
    assertPcm24(native, frames, state.sampleRate);
    function pcm24(bytes, index) {
      const v = bytes[index] | (bytes[index + 1] << 8) | (bytes[index + 2] << 16);
      return (v & 0x800000 ? v - 0x1000000 : v) / 8388608;
    }
    let square = 0,
      fullPeak = 0;
    const sectionLevels = song.sections.map(([name, bar], i) => {
      const begin = Math.round(((bar * 4 * 60) / song.bpm) * state.sampleRate),
        end = Math.min(
          frames,
          Math.round((((song.sections[i + 1]?.[1] ?? song.bars) * 4 * 60) / song.bpm) * state.sampleRate),
        );
      let sum = 0;
      for (let frame = begin; frame < end; frame++)
        for (let ch = 0; ch < 2; ch++) {
          const value = pcm24(wav, 44 + (frame * 2 + ch) * 3);
          sum += value * value;
        }
      const rmsDbfs = 10 * Math.log10(Math.max(1e-20, sum / ((end - begin) * 2)));
      assert(rmsDbfs > -52);
      return { name, rmsDbfs };
    });
    const errors = [0, 0],
      energy = [0, 0],
      maximum = [0, 0];
    for (let i = 44; i < wav.length; i += 3) {
      const value = pcm24(wav, i);
      square += value * value;
      fullPeak = Math.max(fullPeak, Math.abs(value));
      const channel = ((i - 44) / 3) % 2;
      const reference = pcm24(native, i);
      const diff = value - reference;
      maximum[channel] = Math.max(maximum[channel], Math.abs(diff));
      energy[channel] += reference * reference;
      errors[channel] += diff * diff;
    }
    const maxPcmDifference = Math.max(...maximum);
    const pcmComparison = errors.map((error, ch) => {
      assert(energy[ch] > 0);
      const signalToErrorDb = error === 0 ? null : 10 * Math.log10(energy[ch] / error);
      assert(signalToErrorDb === null || signalToErrorDb >= 100, `Channel ${ch} signal/error: ${signalToErrorDb} dB`);
      return { maxDifferenceLsb: maximum[ch] * 8388608, rmsError: Math.sqrt(error / frames), signalToErrorDb };
    });
    assert(maxPcmDifference < 0.0002, "Wasm/native PCM difference exceeds tolerance");
    assert(fullPeak > 0.01 && fullPeak < 1, "Unexpected full-song peak");
    const item = {
      title: song.title,
      slug: song.slug,
      seconds: frames / state.sampleRate,
      sampleRate: state.sampleRate,
      blockSize: state.blockSize,
      samples: seen.size,
      renderSeconds,
      realtimeMultiple: frames / state.sampleRate / renderSeconds,
      p95Ms: first.wall.p95Ms,
      p99Ms: first.wall.p99Ms,
      processBlocks: first.processBlocks,
      processStartBar: dropStartBar,
      profiles,
      pcmComparison,
      memoryBefore: first.memoryBefore,
      memoryAfter: first.memoryAfter,
      processAllocations: 0,
      processDeallocations: 0,
      peakDbfs: 20 * Math.log10(fullPeak),
      rmsDbfs: 10 * Math.log10(square / ((wav.length - 44) / 3)),
      maxPcmDifference,
      sectionLevels,
    };
    report.songs.push(item);
    console.log(JSON.stringify(item));
    // MIDI channel sharing is an export concern; the PCM project remains unrestricted.
    engine.compile(midiSnapshot(snapshot));
    await writeFile(resolve(out, song.slug + ".mid"), engine.exportMidi());
  } finally {
    engine.dispose();
  }
}
await writeFile(resolve(out, "report.json"), JSON.stringify(report, null, 2) + "\n");
