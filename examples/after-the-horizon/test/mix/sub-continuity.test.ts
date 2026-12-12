import { describe, expect, it } from "vitest";
import { checkSubContinuity } from "../../src/export/sub-continuity.js";

function sineTap() {
  const frames = 512;
  const wav = Buffer.alloc(44 + frames * 8);
  wav.write("RIFF");
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(3, 20);
  wav.writeUInt16LE(2, 22);
  wav.writeUInt32LE(48000, 24);
  wav.writeUInt32LE(48000 * 8, 28);
  wav.writeUInt16LE(8, 32);
  wav.writeUInt16LE(32, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(frames * 8, 40);
  for (let i = 0; i < frames; i++) {
    const x = 0.16 * Math.sin((2 * Math.PI * 50 * i) / 48000);
    wav.writeFloatLE(x, 44 + i * 8);
    wav.writeFloatLE(x, 48 + i * 8);
  }
  return { wav, frames };
}

describe("sine sub inspection", () => {
  it("catches a reset in the middle of a sustained cycle", () => {
    const { wav, frames } = sineTap();
    expect(checkSubContinuity(wav, frames).maxStep).toBeCloseTo(0.001047, 6);
    wav.fill(0, 44 + 240 * 8);
    expect(() => checkSubContinuity(wav, frames)).toThrow(/step .*frame 240/);
  });

  it("rejects a truncated, non-finite or stereo signal", () => {
    const { wav, frames } = sineTap();
    expect(() => checkSubContinuity(wav.subarray(0, -8), frames)).toThrow();
    wav.writeFloatLE(0.01, 48);
    expect(() => checkSubContinuity(wav, frames)).toThrow(/mono/);
    wav.writeFloatLE(NaN, 44);
    wav.writeFloatLE(NaN, 48);
    expect(() => checkSubContinuity(wav, frames)).toThrow(/finite/);
  });
});
