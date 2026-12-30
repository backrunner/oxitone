import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Pattern, Project, type ResampleQuality, sampler } from "@oxitone/core";
import { expect, it } from "vitest";
import { WasmEngine } from "../src/wasm.js";

const sampleRate = 48_000;
const blockSize = 128;
const frames = 4096;

function sourceWave(engine: WasmEngine, channels: number) {
  engine.compile(new Project({ sampleRate }));
  const data = Buffer.from(engine.renderWav({ frames: (frames * channels) / 2, bitDepth: "float32" }));
  data.writeUInt16LE(channels, 22);
  data.writeUInt32LE(sampleRate * channels * 4, 28);
  data.writeUInt16LE(channels * 4, 32);
  // Independent spectra and a sub-24-bit right channel catch shuffled lanes,
  // inter-channel leakage and unintended integer quantization.
  for (let i = 0; i < frames; i++) {
    const offset = 44 + i * channels * 4;
    data.writeFloatLE(0.35 * Math.sin(i * 0.17) + 0.12 * Math.cos(i * 1.95), offset);
    if (channels === 2) data.writeFloatLE(2 ** -27 * Math.cos(i * 1.31), offset + 4);
  }
  return data;
}

it.each([1, 2])("preserves %i-channel fractional pitch through full and lite realtime playback", async (channels) => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-pitch-"));
  const engines: WasmEngine[] = [];
  try {
    for (const name of ["oxitone", "oxitone-lite"]) {
      engines.push(await WasmEngine.create(await readFile(new URL(`../dist/${name}.wasm`, import.meta.url))));
    }
    const input = sourceWave(engines[0]!, channels);
    const assetUri = join(dir, "pitch.wav");
    await writeFile(assetUri, input);
    const info = engines[0]!.importSample(input, "wav");
    expect(engines[1]!.importSample(input, "wav")).toEqual(info);

    const project = new Project({ sampleRate, blockSize, seed: 71 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri });
    const instrument = project.addChannel({ instrument: sampler(sample) });
    project
      .addTrack()
      .use(instrument)
      .add(
        new Pattern({
          lengthBeats: 1,
          notes: [{ pitch: 59, start: 0, duration: 1, velocity: 1 }],
        }),
      )
      .at({ bar: 1 });

    const path = join(dir, "native.wav");
    await project.renderWav({ path, bitDepth: "float32", end: { frames: String(frames) } });
    const reference = await readFile(path);
    for (const engine of engines) {
      engine.compile(project);
      engine.transport({ command: "play", frame: 0 });
    }
    // At the source clock only the pitched instrument needs interpolation.
    // The subsequent live blocks must still match the default-tier lite player.
    const full = engines[0]!;
    const before = full.state();
    const render = (resampleQuality?: ResampleQuality) => Buffer.from(full.renderWav({ frames, resampleQuality }));
    const standard = render();
    const fast = render("64-sinc");
    const best = render("512-sinc");
    expect(fast.equals(standard)).toBe(false);
    expect(best.equals(standard)).toBe(false);
    expect(best.equals(fast)).toBe(false);
    expect(standard.equals(render("256-sinc"))).toBe(true);
    expect(fast.equals(render("64-sinc"))).toBe(true);
    // @ts-expect-error Unknown tiers must also fail at the Wasm command boundary.
    expect(() => full.renderWav({ frames, resampleQuality: "128-sinc" })).toThrow();
    expect(standard.equals(render())).toBe(true);
    expect(full.state()).toEqual(before);
    const power = [0, 0],
      error = [0, 0];
    for (let i = 0; i < frames; i += blockSize) {
      const full = engines[0]!.process();
      const lite = engines[1]!.process();
      for (const ch of [0, 1] as const) {
        expect(lite[ch]).toEqual(full[ch]);
        for (let j = 0; j < blockSize; j++) {
          const value = reference.readFloatLE(44 + 8 * (i + j) + 4 * ch);
          power[ch]! += value * value;
          error[ch]! += (value - full[ch][j]!) ** 2;
        }
      }
    }
    for (const ch of [0, 1] as const) {
      expect(power[ch]).toBeGreaterThan(0);
      expect(error[ch]! / power[ch]!).toBeLessThan(1e-12);
    }
  } finally {
    for (const engine of engines) engine.dispose();
    await rm(dir, { recursive: true, force: true });
  }
});
