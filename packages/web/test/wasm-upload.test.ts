import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { Pattern, Project, sampler } from "@oxitone/core";
import { beforeAll, expect, it } from "vitest";
import { checkSampleSize, MAX_INPUT_BYTES, MAX_SAMPLE_BYTES, stageSample, uploadSample } from "../src/upload.js";
import { WasmEngine } from "../src/wasm.js";

let wav: Buffer;
beforeAll(async () => {
  const source = await WasmEngine.create(await readFile(new URL("../dist/oxitone.wasm", import.meta.url)));
  try {
    source.compile(new Project({ sampleRate: 48_000 }));
    wav = Buffer.alloc(MAX_INPUT_BYTES + 44);
    wav.set(source.renderWav({ frames: 1, bitDepth: "float32" }));
    wav.writeUInt32LE(wav.length - 8, 4);
    wav.writeUInt32LE(wav.length - 44, 40);
    for (let frame = 0; frame < 8192; frame++) {
      const value = 2 ** -20 * Math.sin((2 * Math.PI * 997 * frame) / 48_000);
      wav.writeFloatLE(value, 44 + frame * 8);
      wav.writeFloatLE(-value, 48 + frame * 8);
    }
    wav.writeFloatLE(1.125, wav.length - 4);
  } finally {
    source.dispose();
  }
});

it.each(["oxitone", "oxitone-lite"])("imports a float WAV beyond the ABI transfer size in %s", async (name) => {
  const engine = await WasmEngine.create(await readFile(new URL(`../dist/${name}.wasm`, import.meta.url)));
  try {
    expect(() => engine.command({ type: "importSample", format: "wav" }, wav)).toThrow(/byte limit/);
    const info = engine.importSample(wav, "wav");
    expect(info).toMatchObject({
      sha256: createHash("sha256").update(wav).digest("hex"),
      sampleRate: 48_000,
      channels: 2,
      sourceBitDepth: 32,
      frames: String(MAX_INPUT_BYTES / 8),
    });
    const project = new Project({ sampleRate: 48_000 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: "memory:large" });
    const channel = project.addChannel({ instrument: sampler(sample) });
    project
      .addTrack()
      .use(channel)
      .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 1 }] }))
      .at({ bar: 1 });
    engine.compile(project);
    const chunk = { type: "importSampleChunk", format: "wav", totalBytes: 12 };
    expect(engine.command({ ...chunk, offset: 0 }, wav.subarray(0, 8))).toBeNull();
    expect(() => engine.command({ ...chunk, offset: 8 }, new Uint8Array(4))).toThrow();
    expect(() => engine.command({ ...chunk, offset: 8 }, new Uint8Array(4))).toThrow(/no pending/);
    engine.transport({ command: "play" });
    let peak = 0;
    for (let i = 0; i < 24; i++) for (const value of engine.process()[0]) peak = Math.max(peak, Math.abs(value));
    expect(peak).toBeGreaterThan(1e-8);
    expect(peak).toBeLessThan(2 ** -16);
  } finally {
    engine.dispose();
  }
});

it("bounds total bytes before upload and preserves the first error while cancelling", () => {
  expect(() => checkSampleSize(MAX_SAMPLE_BYTES)).not.toThrow();
  expect(() => checkSampleSize(MAX_SAMPLE_BYTES + 1)).toThrow(/256 MiB/);
  const calls: unknown[] = [];
  const runtime = {
    command<T>(request: Record<string, unknown>, bytes?: Uint8Array): T {
      calls.push([request.type, request.offset, bytes?.byteLength]);
      if (request.type === "cancelSampleImport") throw new Error("instance trapped");
      if (request.offset !== 0) throw new Error("allocation rejected");
      return null as T;
    },
  };
  expect(() => uploadSample(runtime, wav, "wav")).toThrow("allocation rejected");
  const chunk = 8 * 1024 * 1024;
  expect(calls).toEqual([
    ["importSampleChunk", 0, chunk],
    ["importSampleChunk", chunk, chunk],
    ["cancelSampleImport", undefined, undefined],
  ]);
});

it.each(["oxitone", "oxitone-lite"])("stages an inspected sample while rendering in %s", async (name) => {
  const bytes = await readFile(new URL(`../dist/${name}.wasm`, import.meta.url));
  const engine = await WasmEngine.create(bytes);
  try {
    const file = Buffer.from(wav.subarray(0, 512 * 1024 + 44));
    file.writeUInt32LE(file.length - 8, 4);
    file.writeUInt32LE(file.length - 44, 40);
    const inspector = await WasmEngine.create(bytes);
    const info = inspector.importSample(file, "wav");
    inspector.dispose();

    engine.compile(new Project({ sampleRate: 48000, blockSize: 128 }));
    engine.transport({ command: "play" });
    let blocks = 0;
    const refill = () => {
      expect(engine.process()[0]).toHaveLength(128);
      blocks++;
    };
    const bad = Buffer.from(file);
    bad[bad.length - 1] = 1;
    expect(() => stageSample(engine, bad, info, refill)).toThrow(/digest/);
    expect(stageSample(engine, file, info, refill)).toEqual(info);
    expect(blocks).toBe(10);
    expect(engine.state().cursor).toBe(String(128 * blocks));

    const project = new Project({ sampleRate: 48_000 });
    project.addSample({ ...info, frames: BigInt(info.frames), assetUri: "memory:staged" });
    expect(engine.compile(project).state).toBe("playing");
  } finally {
    engine.dispose();
  }
});
