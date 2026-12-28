import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Pattern, Project, sampler } from "@oxitone/core";
import { afterAll, beforeAll, expect, it } from "vitest";
import { WasmEngine } from "../src/wasm.js";

let engine: WasmEngine;
let dir: string;
beforeAll(async () => {
  dir = await mkdtemp(join(tmpdir(), "oxitone-web-precision-"));
  engine = await WasmEngine.create(await readFile(new URL("../dist/oxitone.wasm", import.meta.url)));
});
afterAll(async () => {
  engine?.dispose();
  await rm(dir, { recursive: true, force: true });
});

async function quietProject(
  sampleRate: number,
  signal = (phase: number): readonly [number, number] => {
    // This signal would vanish if any intermediate step converted to PCM16.
    const value = 2 ** -20 * Math.sin(phase);
    return [value, -value];
  },
) {
  const sourceRate = 44_100;
  engine.compile(new Project({ sampleRate: sourceRate }));
  const bytes = Buffer.from(engine.renderWav({ frames: 8192, bitDepth: "float32" }));
  for (let frame = 0; frame < 8192; frame++) {
    const [left, right] = signal((2 * Math.PI * 997 * frame) / sourceRate);
    bytes.writeFloatLE(left, 44 + frame * 8);
    bytes.writeFloatLE(right, 48 + frame * 8);
  }
  const path = join(dir, "quiet.wav");
  await writeFile(path, bytes);
  const info = engine.importSample(bytes, "wav");
  const project = new Project({ sampleRate, seed: 99 });
  const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: path });
  const channel = project.addChannel({ instrument: sampler(sample) });
  project
    .addTrack()
    .use(channel)
    .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 1 }] }))
    .at({ bar: 1 });
  engine.compile(project);
  return { project, channel, bytes };
}

it.each([44_100, 48_000, 96_000])(
  "keeps sub-16-bit PCM through native and Wasm playback at %i Hz",
  async (sampleRate) => {
    const { project } = await quietProject(sampleRate);
    const path = join(dir, "native.wav");
    const frames = 4097;
    for (const bitDepth of [16, 24, "float32"] as const) {
      const bits = bitDepth === "float32" ? 32 : bitDepth;
      const wasm = Buffer.from(engine.renderWav({ bitDepth, frames, dither: "none" }));
      await project.renderWav({
        path,
        bitDepth,
        end: { frames: String(frames) },
        dither: "none",
      });
      const native = await readFile(path);
      expect(wasm.readUInt32LE(24)).toBe(sampleRate);
      expect(wasm.readUInt16LE(34)).toBe(bits);
      expect(wasm.length).toBe(44 + frames * (bits / 4));
      expect(wasm.subarray(0, 44)).toEqual(native.subarray(0, 44));
      if (bitDepth !== "float32") {
        expect(wasm.subarray(44).some((byte) => byte !== 0)).toBe(bitDepth === 24);
        expect(wasm.equals(native)).toBe(true);
        continue;
      }
      let peak = 0,
        power = 0,
        error = 0;
      for (let i = 44; i < wasm.length; i += 4) {
        const value = native.readFloatLE(i);
        peak = Math.max(peak, Math.abs(value));
        power += value * value;
        error += (value - wasm.readFloatLE(i)) ** 2;
      }
      expect(peak).toBeGreaterThan(2 ** -24);
      expect(peak).toBeLessThan(2 ** -16);
      expect(error / power).toBeLessThan(1e-10);
    }
  },
);

it("keeps asymmetric stereo PCM intact through neutral channel and master inserts", async () => {
  const frames = 4097;
  const signal = (phase: number) => [0.5 * Math.sin(phase), 2 ** -27 * Math.cos(phase)] as const;
  const { project, channel, bytes } = await quietProject(44_100, signal);
  const lite = await WasmEngine.create(await readFile(new URL("../dist/oxitone-lite.wasm", import.meta.url)));
  const render = async () => {
    const path = join(dir, "asymmetric.wav");
    await project.renderWav({ path, end: { frames: String(frames) }, bitDepth: "float32" });
    const outputs = [(await readFile(path)).subarray(44)];
    for (const runtime of [engine, lite]) {
      runtime.compile(project);
      runtime.transport({ command: "play", frame: 0 });
      // Lite supports live PCM without the WAV exporter.
      const pcm = Buffer.alloc(frames * 8);
      let frame = 0;
      while (frame < frames) {
        const [left, right] = runtime.process();
        for (let i = 0; i < left.length && frame < frames; i++, frame++) {
          pcm.writeFloatLE(left[i]!, frame * 8);
          pcm.writeFloatLE(right[i]!, frame * 8 + 4);
        }
      }
      runtime.transport({ command: "stop" });
      outputs.push(pcm);
    }
    return outputs;
  };
  try {
    lite.importSample(bytes, "wav");
    const before = await render();
    const neutral = { pluginId: "oxitone.utility", pluginVersion: "1.0.0", parameters: {} };
    channel.addEffect({ ...neutral, mix: 0.37 });
    project.master.addEffect(neutral);
    const after = await render();
    for (const [index, original] of before.entries()) {
      let left = 0;
      let right = 0;
      for (let i = 0; i < original.length; i += 8) {
        left = Math.max(left, Math.abs(original.readFloatLE(i)));
        right = Math.max(right, Math.abs(original.readFloatLE(i + 4)));
      }
      expect(left).toBeGreaterThan(0.1);
      expect(right).toBeGreaterThan(2 ** -31);
      expect(right).toBeLessThan(2 ** -25);
      expect.soft(after[index]!.equals(original), ["native", "full", "lite"][index]).toBe(true);
    }
  } finally {
    lite.dispose();
  }
});

it.each([
  ["oxitone.distortion", { mode: 3, bias: 0.5 }],
  ["oxitone.exciter", { color: -1, midAmount: 0, highAmount: 1 }],
] as const)("preserves the small-signal response of %s across native and Wasm", async (pluginId, parameters) => {
  const frames = 4097;
  async function response(level: number) {
    const { project, channel } = await quietProject(96_000, (phase) => [
      level * Math.sin(phase),
      level * Math.cos(phase),
    ]);
    channel.addEffect({ pluginId, pluginVersion: "1.0.0", parameters });
    const path = join(dir, "biased.wav");
    await project.renderWav({ path, end: { frames: String(frames) }, bitDepth: "float32" });
    engine.compile(project);
    const wasm = Buffer.from(engine.renderWav({ frames, bitDepth: "float32" }));
    return [await readFile(path), wasm].map((wav) => {
      expect(wav.length).toBe(44 + frames * 8);
      return Float64Array.from({ length: frames * 2 }, (_, i) => wav.readFloatLE(44 + 4 * i) / level);
    });
  }
  // Compare scaled responses at the same operating point near silence.
  // Allow small changes from the nonlinear transfer curve itself.
  const reference = await response(2 ** -17);
  for (const level of [2 ** -23, 2 ** -27]) {
    const signals = await response(level);
    for (const [i, signal] of signals.entries()) {
      const original = reference[i]!;
      const power = original.reduce((sum, x) => sum + x * x, 0);
      const error = signal.reduce((sum, x, n) => sum + (x - original[n]!) ** 2, 0);
      expect(power).toBeGreaterThan(1);
      expect(error / power).toBeLessThan(1e-8);
    }
  }
});

it("rejects oversized source planes before decoding and preserves playback", () => {
  engine.compile(new Project({ sampleRate: 48_000 }));
  engine.transport({ command: "play", frame: 456 });
  const before = engine.state();
  // 3 min of eight-channel 24-bit FLAC at 192 kHz. The final stereo
  // segment fits, but the eight source planes plus the downmix cannot.
  const header = Buffer.alloc(42);
  header.write("fLaC");
  header[4] = 0x80;
  header[7] = 34;
  header.writeUInt16BE(4096, 8);
  header.writeUInt16BE(4096, 10);
  const frames = 180n * 192_000n;
  header.writeBigUInt64BE((192_000n << 44n) | (7n << 41n) | (23n << 36n) | frames, 18);
  expect(() => engine.importSample(header, "flac")).toThrow(expect.objectContaining({ code: "BudgetExceeded" }));
  expect(engine.state()).toEqual(before);
  engine.process();
  expect(BigInt(engine.state().cursor)).toBeGreaterThan(456n);
});

it("matches the native dither stream on digital silence", async () => {
  const project = new Project({ sampleRate: 48_000, seed: 83 });
  engine.compile(project);
  for (const bitDepth of [16, 24] as const) {
    const path = join(dir, "dither.wav");
    const wasm = Buffer.from(engine.renderWav({ frames: 257, bitDepth, dither: "tpdf" }));
    expect(wasm.equals(engine.renderWav({ frames: 257, bitDepth }))).toBe(true);
    await project.renderWav({ path, end: { frames: "257" }, bitDepth, dither: "tpdf" });
    expect(wasm.subarray(44).some((byte) => byte !== 0)).toBe(true);
    expect(wasm.equals(await readFile(path))).toBe(true);
  }
});

it("defaults to float32 without dither and rejects ambiguous encodings", () => {
  engine.compile(new Project());
  const frames = 257;
  const wav = Buffer.from(engine.renderWav({ frames }));
  expect(wav.readUInt16LE(20)).toBe(3);
  expect(wav.readUInt16LE(34)).toBe(32);
  expect(wav.subarray(44).every((byte) => byte === 0)).toBe(true);
  for (const dither of ["none", "tpdf"] as const) {
    expect(wav.equals(engine.renderWav({ frames, bitDepth: "float32", dither }))).toBe(true);
  }
  // @ts-expect-error A number cannot distinguish integer PCM32 from IEEE float.
  expect(() => engine.renderWav({ frames, bitDepth: 32 })).toThrow(/bitDepth/);
  // @ts-expect-error The mode names match native RenderOptions.
  expect(() => engine.renderWav({ frames, dither: false })).toThrow();
});

it("replays accepted host events offline without moving the live cursor", async () => {
  const { project, channel } = await quietProject(48_000);
  const render = () => Buffer.from(engine.renderWav({ frames: 4097 }));
  const dry = render();
  engine.setParameter(channel.id, "level", 0, 1000);
  const scheduled = render();
  expect(scheduled.equals(dry)).toBe(false);
  engine.compile(project);
  engine.transport({ command: "seek", frame: 1000 });
  engine.setParameter(channel.id, "level", 0);
  expect(render().equals(scheduled)).toBe(true);
  expect(engine.state().cursor).toBe("1000");
  engine.compile(project);
  expect(render().equals(dry)).toBe(true);
});
