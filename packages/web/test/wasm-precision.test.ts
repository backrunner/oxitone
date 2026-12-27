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

async function quietProject(sampleRate: number) {
  const sourceRate = 44_100;
  engine.compile(new Project({ sampleRate: sourceRate }));
  const bytes = Buffer.from(engine.renderWav({ frames: 8192, bitDepth: 32 }));
  // This signal would vanish if any intermediate step converted to PCM16.
  for (let frame = 0; frame < 8192; frame++) {
    const value = 2 ** -20 * Math.sin((2 * Math.PI * 997 * frame) / sourceRate);
    bytes.writeFloatLE(value, 44 + frame * 8);
    bytes.writeFloatLE(-value, 48 + frame * 8);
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
  return { project, channel };
}

it.each([44_100, 48_000, 96_000])(
  "keeps sub-16-bit PCM through native and Wasm playback at %i Hz",
  async (sampleRate) => {
    const { project } = await quietProject(sampleRate);
    const path = join(dir, "native.wav");
    const frames = 4097;
    for (const bitDepth of [16, 24, 32] as const) {
      const wasm = Buffer.from(engine.renderWav({ bitDepth, frames, dither: false }));
      await project.renderWav({
        path,
        bitDepth: bitDepth === 32 ? "float32" : bitDepth,
        end: { frames: String(frames) },
        dither: "none",
      });
      const native = await readFile(path);
      expect(wasm.readUInt32LE(24)).toBe(sampleRate);
      expect(wasm.readUInt16LE(34)).toBe(bitDepth);
      expect(wasm.length).toBe(44 + frames * (bitDepth / 4));
      expect(wasm.subarray(0, 44)).toEqual(native.subarray(0, 44));
      if (bitDepth !== 32) {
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

it("matches the native dither stream on digital silence", async () => {
  const project = new Project({ sampleRate: 48_000, seed: 83 });
  engine.compile(project);
  for (const bitDepth of [16, 24] as const) {
    const path = join(dir, "dither.wav");
    const wasm = Buffer.from(engine.renderWav({ frames: 257, bitDepth, dither: true }));
    await project.renderWav({ path, end: { frames: "257" }, bitDepth, dither: "tpdf" });
    expect(wasm.subarray(44).some((byte) => byte !== 0)).toBe(true);
    expect(wasm.equals(await readFile(path))).toBe(true);
  }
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
