import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { inspectSections } from "../../src/export/verify.js";

it("measures the width of bass independently of wide midrange chords", () => {
  const dir = mkdtempSync(join(tmpdir(), "oxitone-bass-meter-"));
  try {
    const rate = 48000,
      wav = Buffer.alloc(44 + rate * 6);
    wav.write("RIFF");
    wav.writeUInt32LE(wav.length - 8, 4);
    wav.write("WAVEfmt ", 8);
    wav.writeUInt32LE(16, 16);
    wav.writeUInt16LE(1, 20);
    wav.writeUInt16LE(2, 22);
    wav.writeUInt32LE(rate, 24);
    wav.writeUInt32LE(rate * 6, 28);
    wav.writeUInt16LE(6, 32);
    wav.writeUInt16LE(24, 34);
    wav.write("data", 36);
    wav.writeUInt32LE(rate * 6, 40);
    const width = (sideHz: number) => {
      for (let i = 0; i < rate; i++) {
        const mid = Math.sin((2 * Math.PI * 55 * i) / rate),
          side = Math.sin((2 * Math.PI * sideHz * i) / rate);
        wav.writeIntLE(Math.round((mid + side) * 2e6), 44 + i * 6, 3);
        wav.writeIntLE(Math.round((mid - side) * 2e6), 47 + i * 6, 3);
      }
      const path = join(dir, "tones.wav");
      writeFileSync(path, wav);
      return inspectSections(path, [["tones", 0]], 240, 1)[0]!.lowSideToMidDb;
    };
    expect(width(850)).toBeLessThan(-40);
    expect(Math.abs(width(65))).toBeLessThan(1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
