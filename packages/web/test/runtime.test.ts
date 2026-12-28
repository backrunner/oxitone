import { readFile } from "node:fs/promises";
import { afterEach, describe, expect, it } from "vitest";
import { Pattern, Project, effect, sampler, wavetable } from "@oxitone/core";
import { WasmRuntime } from "../src/runtime.js";

const runtimes: WasmRuntime[] = [];

async function createRuntime(file = "../dist/oxitone.wasm") {
  const runtime = await WasmRuntime.create(await readFile(new URL(file, import.meta.url)));
  runtimes.push(runtime);
  return runtime;
}

function readCustomSectionNames(bytes: Uint8Array): string[] {
  const names: string[] = [];
  const readUleb = (start: number): [number, number] => {
    let value = 0;
    let shift = 0;
    let pos = start;
    for (;;) {
      const byte = bytes[pos++]!;
      value |= (byte & 0x7f) << shift;
      if ((byte & 0x80) === 0) return [value, pos];
      shift += 7;
    }
  };
  let pos = 8;
  while (pos < bytes.length) {
    const id = bytes[pos++]!;
    const [len, bodyStart] = readUleb(pos);
    if (id === 0) {
      const [nameLen, nameStart] = readUleb(bodyStart);
      names.push(new TextDecoder().decode(bytes.subarray(nameStart, nameStart + nameLen)));
    }
    pos = bodyStart + len;
  }
  return names;
}

afterEach(() => {
  for (const runtime of runtimes.splice(0)) runtime.dispose();
});

describe("schema-free WasmRuntime and packaging invariants", () => {
  it.each(["oxitone", "oxitone-lite"])(
    "%s rejects an oversized rate conversion before it can invalidate the current graph",
    async (name) => {
      const source = await createRuntime();
      source.compileSnapshot(new Project({ sampleRate: 44100 }).snapshot());
      const bytes = source.renderWav({ frames: 65536, bitDepth: "float32" });
      const runtime = await createRuntime(`../dist/${name}.wasm`);
      const info = runtime.importSample(bytes, "wav");
      const project = new Project({ sampleRate: 192000, blockSize: 128 });
      runtime.compileSnapshot(project.snapshot());
      runtime.transport({ command: "play", frame: 0 });
      runtime.process();
      const before = runtime.state();
      const memory = runtime.memoryDiagnostics().bytes;
      project.addSample({ ...info, frames: BigInt(info.frames), assetUri: "memory:probe" });
      const snapshot = project.snapshot();
      const sample = snapshot.samples[0]!;
      // 512 distinct edits would retain more than 1 GiB at the target rate.
      // Only a half-MiB file needs to be uploaded to exercise this boundary.
      const samples = Array.from({ length: 512 }, (_, i) => ({
        ...sample,
        id: `smp_budget_${i}`,
        edits: { endFrame: String(65536 - i) },
      }));
      expect(() => runtime.compileSnapshot({ ...snapshot, samples })).toThrowError(
        expect.objectContaining({ code: "InvalidProject", message: expect.stringMatching(/192000 Hz.*memory/) }),
      );
      expect(runtime.memoryDiagnostics().bytes - memory).toBeLessThan(16 * 1024 * 1024);
      expect(runtime.state()).toEqual(before);
      runtime.process();
      expect(runtime.state().cursor).toBe("256");
      // Identical edits must reuse a single prepared segment.
      const shared = samples.map(({ id }) => ({ ...sample, id }));
      expect(runtime.compileSnapshot({ ...snapshot, samples: shared }).sampleRate).toBe(192000);
    },
  );

  it("compiles snapshots and relies on Rust validation without pulling Zod into worker code", async () => {
    const runtime = await createRuntime();
    const project = new Project({ seed: 11 });
    const channel = project.addChannel({ instrument: wavetable({ oscA: { wave: "saw" } }), level: 0.4 });
    project
      .addTrack()
      .use(channel)
      .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))
      .at({ bar: 1 });

    const snapshot = project.snapshot();
    runtime.compileSnapshot(snapshot);
    runtime.transport({ command: "play" });
    const before = runtime.memoryDiagnostics();
    let peak = 0;
    for (let i = 0; i < 64; i++) {
      for (const sample of runtime.process()[0]) peak = Math.max(peak, Math.abs(sample));
    }
    expect(peak).toBeGreaterThan(0.01);
    expect(runtime.memoryDiagnostics()).toEqual(before);

    const broken = structuredClone(snapshot);
    broken.channels[0]!.mixerChannelId = "mix_missing";
    const stateBeforeFailure = runtime.state();
    expect(() => runtime.compileSnapshot(broken)).toThrow();
    expect(runtime.state()).toEqual(stateBeforeFailure);
  });

  it("keeps worker and runtime modules free of @oxitone/protocol and zod runtime imports", async () => {
    for (const file of [
      "../dist/runtime.js",
      "../dist/worker.js",
      "../dist/worklet.js",
      "../dist/live-import.js",
      "../dist/upload.js",
    ]) {
      const source = await readFile(new URL(file, import.meta.url), "utf8");
      expect(source).not.toMatch(/from\s+["']@oxitone\/protocol/);
      expect(source).not.toMatch(/from\s+["']zod/);
    }
  });

  it("strips the Wasm name section and host workspace paths from full and lite artifacts", async () => {
    const fullBytes = await readFile(new URL("../dist/oxitone.wasm", import.meta.url));
    const liteBytes = await readFile(new URL("../dist/oxitone-lite.wasm", import.meta.url));
    expect(liteBytes.byteLength).toBeLessThan(fullBytes.byteLength);
    for (const bytes of [fullBytes, liteBytes]) {
      expect(readCustomSectionNames(bytes)).not.toContain("name");
      const ascii = Buffer.from(bytes).toString("latin1");
      expect(ascii).not.toContain("/Users/");
    }
  });

  it("runs core synths, WAV sampler, and core effects on oxitone-lite.wasm while rejecting disabled features cleanly", async () => {
    const full = await createRuntime("../dist/oxitone.wasm");
    const sourceProject = new Project({ seed: 17 });
    sourceProject
      .addTrack()
      .use(sourceProject.addChannel({ instrument: wavetable({ oscA: { wave: "saw" } }), level: 0.4 }))
      .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))
      .at({ bar: 1 });
    full.compileSnapshot(sourceProject.snapshot());
    const wavBytes = full.renderWav({ frames: 8192, bitDepth: "float32" });

    const lite = await createRuntime("../dist/oxitone-lite.wasm");
    const info = lite.importSample(wavBytes, "wav");
    expect(info).toEqual(full.importSample(wavBytes, "wav"));
    const project = new Project({ seed: 19 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: "memory:lite-pad" });
    const channel = project.addChannel({
      instrument: sampler(sample),
      level: 0.5,
      effectChain: [effect("filter", { cutoffHz: 2400 }), effect("reverb", { decaySeconds: 1.2 })],
    });
    project.master.addEffect(effect("limiter", { ceilingDb: -1 }));
    project
      .addTrack()
      .use(channel)
      .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.9 }] }))
      .at({ bar: 1 });

    lite.compileSnapshot(project.snapshot());
    lite.transport({ command: "play" });
    const before = lite.memoryDiagnostics();
    let peak = 0;
    for (let i = 0; i < 64; i++) {
      for (const sampleValue of lite.process()[0]) peak = Math.max(peak, Math.abs(sampleValue));
    }
    expect(peak).toBeGreaterThan(0.01);
    expect(lite.memoryDiagnostics()).toEqual(before);

    expect(() => lite.importSample(new Uint8Array([0xff, 0xfb, 0x90, 0x00]), "mp3")).toThrow(/not enabled/);
    expect(() => lite.renderWav({ frames: 128 })).toThrow(/not enabled/);
    expect(() => lite.exportMidi()).toThrow(/not enabled/);
    // Recoverable feature rejections must not poison the active realtime graph.
    expect(() => lite.process()).not.toThrow();
  });
});
