import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Pattern, Project, sampler, WasmEngine } from "@oxitone/web";

const frames = 8192;
const large = process.env.OXITONE_WEB_LIVE_IMPORT === "1";

async function makeReference(sampleRate) {
  const engine = await WasmEngine.create(await readFile(new URL(import.meta.resolve("@oxitone/web/oxitone.wasm"))));
  try {
    const sourceRate = 44100;
    engine.compile(new Project({ sampleRate: sourceRate }));
    const prefix = engine.renderWav({ frames, bitDepth: "float32" });
    const bytes = Buffer.alloc(large ? 64 * 1024 * 1024 + 44 : prefix.length);
    bytes.set(prefix);
    bytes.writeUInt32LE(bytes.length - 8, 4);
    bytes.writeUInt32LE(bytes.length - 44, 40);
    if (large) bytes.writeFloatLE(1.125, bytes.length - 4);
    for (let i = 0; i < frames; i++) {
      const phase = (2 * Math.PI * i) / sourceRate;
      const scale = large ? 0.5 : 2 ** -20;
      bytes.writeFloatLE(scale * Math.sin(997 * phase), 44 + 8 * i);
      bytes.writeFloatLE(2 ** -27 * Math.sin(1592 * phase), 48 + 8 * i);
    }
    const info = engine.importSample(bytes, "wav");
    const project = new Project({ sampleRate, seed: 99, blockSize: 128 });
    const sample = project.addSample({
      ...info,
      frames: BigInt(info.frames),
      assetUri: "quiet.wav",
      edits: { endFrame: String(frames) },
    });
    const channel = project.addChannel({ instrument: sampler(sample) });
    project
      .addTrack()
      .use(channel)
      .add(
        new Pattern({
          lengthBeats: 1,
          notes: [{ pitch: 60, start: 0, duration: 1, velocity: 1 }],
        }),
      )
      .at({ bar: 1 });
    engine.compile(project);
    engine.transport({ command: "play", frame: 0 });
    const pcm = [new Float32Array(frames), new Float32Array(frames)];
    for (let offset = 0; offset < frames; offset += 128) {
      const block = engine.process();
      pcm[0].set(block[0], offset);
      pcm[1].set(block[1], offset);
    }
    // Compare the dry reference with a partial channel mix and a full
    // master insert in the browser. Neither should change either plane.
    const neutral = { pluginId: "oxitone.utility", pluginVersion: "1.0.0", parameters: {} };
    channel.addEffect({ ...neutral, mix: 0.37 });
    project.master.addEffect(neutral);
    return { snapshot: project.snapshot(), base64: bytes.subarray(0, prefix.length).toString("base64"), pcm };
  } finally {
    engine.dispose();
  }
}

async function capture({ moduleSource, snapshot, base64, first, frames }) {
  const { session } = window.oxitone;
  const { context, output } = session;
  if (context.sinkId?.type !== "none") throw new Error("A no-device output is required");
  // Exercise a caller-owned subarray and an optional file larger than one ABI
  // transfer without pushing the entire payload through Playwright.
  const sample = snapshot.samples[0];
  const length = Number(sample.frames) * 8 + 44;
  const bytes = new Uint8Array(length + 32).subarray(16, length + 16);
  const prefix = Uint8Array.from(atob(base64), (ch) => ch.charCodeAt(0));
  bytes.set(prefix);
  if (length > prefix.length) new DataView(bytes.buffer, bytes.byteOffset).setFloat32(length - 4, 1.125, true);
  const start = await session.state();
  const beforeImport = session.diagnostics();
  if (!beforeImport.running || start.state !== "playing") throw new Error("Expected active playback");
  const begin = performance.now();
  const info = await session.importSample(bytes, "wav");
  const elapsed = performance.now() - begin;
  if (bytes.byteLength !== length || bytes[0] !== 82) throw new Error("Caller buffer was detached or modified");
  if (info.sha256 !== sample.sha256 || info.frames !== sample.frames || info.sourceBitDepth !== 32)
    throw new Error("Sample metadata mismatch");
  const end = await session.state();
  let rejected = false;
  try {
    await session.importSample(bytes.subarray(0, 8), "wav");
  } catch (error) {
    if (error.code !== "AssetUnavailable") throw error;
    rejected = true;
  }
  const after = session.diagnostics();
  if (!rejected || !after.running || end.state !== "playing") throw new Error("Import disturbed playback");
  const liveImport = {
    bytes: length,
    elapsed,
    advance: Number(end.cursor) - Number(start.cursor),
    newUnderruns: after.underruns - beforeImport.underruns,
  };
  await session.stop();
  await context.suspend();
  await session.update(snapshot, { buffering: "playback" });
  const url = URL.createObjectURL(new Blob([moduleSource], { type: "text/javascript" }));
  try {
    await context.audioWorklet.addModule(url);
  } finally {
    URL.revokeObjectURL(url);
  }
  const left = new SharedArrayBuffer(2 * context.sampleRate * 4);
  const right = new SharedArrayBuffer(left.byteLength);
  const tap = new AudioWorkletNode(context, "oxitone-capture", {
    numberOfOutputs: 0,
    processorOptions: { left, right },
  });
  output.connect(tap);
  try {
    const before = session.diagnostics().underruns;
    await session.play(0);
    const deadline = performance.now() + 5000;
    while (Number((await session.state()).cursor) < frames + 128) {
      if (performance.now() > deadline) throw new Error("Worklet cursor stalled");
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
    await context.suspend();
    const samples = [new Float32Array(left), new Float32Array(right)];
    // Skip only the whole silent quanta before the worker starts. Keep graph latency
    // and use the same offset for both channels so missing frames or drift fail.
    const start = samples[0].findIndex((x) => x !== 0) - first;
    if (start < 0 || start % 128 || start + frames > samples[0].length) throw new Error("Invalid PCM start");
    return {
      liveImport,
      pcm: samples.map((data) => Array.from(data.subarray(start, start + frames))),
      underruns: session.diagnostics().underruns - before,
    };
  } finally {
    output.disconnect(tap);
    await session.stop();
  }
}

export async function measurePrecision(page, sampleRate) {
  const { snapshot, base64, pcm } = await makeReference(sampleRate);
  const first = pcm[0].findIndex((x) => x !== 0);
  assert(first >= 0);
  const moduleSource = await readFile(new URL("./capture-processor.mjs", import.meta.url), "utf8");
  const actual = await page.evaluate(capture, { moduleSource, snapshot, base64, first, frames });
  assert.equal(actual.underruns, 0);
  assert.equal(actual.liveImport.newUnderruns, 0);
  if (large) {
    const { elapsed, advance } = actual.liveImport;
    assert(advance > (elapsed * sampleRate) / 2000, "Playback stalled during the large import");
  }
  const channels = pcm.map((reference, c) => {
    let peak = 0,
      signal = 0,
      error = 0,
      maxDifference = 0;
    for (let i = 0; i < frames; i++) {
      const x = reference[i];
      const delta = actual.pcm[c][i] - x;
      peak = Math.max(peak, Math.abs(x));
      maxDifference = Math.max(maxDifference, Math.abs(delta));
      signal += x * x;
      error += delta * delta;
    }
    if (large && c === 0) assert(peak > 0.1 && peak < 1);
    else assert(peak > 0 && peak < (c ? 2 ** -24 : 2 ** -16));
    const snrDb = error === 0 ? null : 10 * Math.log10(signal / error);
    assert(
      error < signal * 1e-10,
      `Web Audio channel ${c} at ${sampleRate} Hz lost precision (SNR ${snrDb} dB, peak error ${maxDifference})`,
    );
    return { peak, maxDifference, snrDb };
  });
  return { sampleRate, frames, channels, underruns: actual.underruns, liveImport: actual.liveImport };
}
