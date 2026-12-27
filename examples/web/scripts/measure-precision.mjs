import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Pattern, Project, sampler, WasmEngine } from "@oxitone/web";

const frames = 8192;

async function makeReference(sampleRate) {
  const engine = await WasmEngine.create(await readFile(new URL(import.meta.resolve("@oxitone/web/oxitone.wasm"))));
  try {
    const sourceRate = 44100;
    engine.compile(new Project({ sampleRate: sourceRate }));
    const bytes = Buffer.from(engine.renderWav({ frames, bitDepth: "float32" }));
    for (let i = 0; i < frames; i++) {
      const phase = (2 * Math.PI * i) / sourceRate;
      bytes.writeFloatLE(2 ** -20 * Math.sin(997 * phase), 44 + 8 * i);
      bytes.writeFloatLE(2 ** -27 * Math.sin(1592 * phase), 48 + 8 * i);
    }
    const info = engine.importSample(bytes, "wav");
    const project = new Project({ sampleRate, seed: 99, blockSize: 128 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: "quiet.wav" });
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
    return { snapshot: project.snapshot(), base64: bytes.toString("base64"), pcm };
  } finally {
    engine.dispose();
  }
}

async function capture({ moduleSource, snapshot, base64, first, frames }) {
  const { session } = window.oxitone;
  const { context, output } = session;
  if (context.sinkId?.type !== "none") throw new Error("A no-device output is required");
  await session.stop();
  await context.suspend();
  const bytes = Uint8Array.from(atob(base64), (ch) => ch.charCodeAt(0));
  const info = await session.importSample(bytes, "wav");
  if (info.sha256 !== snapshot.samples[0].sha256) throw new Error("Sample hash mismatch");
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
    assert(peak > 0 && peak < (c ? 2 ** -24 : 2 ** -16));
    assert(error < signal * 1e-10, `Channel ${c} lost precision in the Web Audio path`);
    return { peak, maxDifference, snrDb: error === 0 ? null : 10 * Math.log10(signal / error) };
  });
  return { sampleRate, frames, channels, underruns: actual.underruns };
}
