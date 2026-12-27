import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ErrorCode } from "@oxitone/protocol";
import { loadNativeBinding } from "../../src/load.js";
import { encodeOggVorbis, inspectSample } from "../../src/index.js";

/** A float32 stereo WAV of two quiet sines. */
function toneWav(path: string, frames: number): void {
  const data = Buffer.alloc(frames * 8);
  for (let i = 0; i < frames; i++) {
    data.writeFloatLE(Math.sin(i * 0.0626) * 0.5, i * 8);
    data.writeFloatLE(Math.sin(i * 0.0313) * 0.25, i * 8 + 4);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0, "ascii");
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8, "ascii");
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(3, 20);
  header.writeUInt16LE(2, 22);
  header.writeUInt32LE(44_100, 24);
  header.writeUInt32LE(44_100 * 8, 28);
  header.writeUInt16LE(8, 32);
  header.writeUInt16LE(32, 34);
  header.write("data", 36, "ascii");
  header.writeUInt32LE(data.length, 40);
  writeFileSync(path, Buffer.concat([header, data]));
}

describe("versioned sample inspection command", () => {
  it("returns structured errors for malformed commands and checks version before file access", () => {
    const binding = loadNativeBinding();
    for (const [request, code] of [
      ["not json", ErrorCode.InvalidProject],
      [JSON.stringify({ protocolVersion: "1.0" }), ErrorCode.InvalidProject],
      [JSON.stringify({ protocolVersion: "99.0", path: "" }), ErrorCode.ProtocolVersionUnsupported],
    ]) {
      try {
        binding.inspectSample(request!);
        expect.unreachable("invalid inspection request succeeded");
      } catch (error) {
        expect(JSON.parse((error as Error).message)).toMatchObject({ code });
      }
    }
  });
  it("validates cache commands and protocol before accessing source or destination", () => {
    const binding = loadNativeBinding();
    for (const [request, code] of [
      ["not json", ErrorCode.InvalidProject],
      [JSON.stringify({ protocolVersion: "1.0", path: "missing" }), ErrorCode.InvalidProject],
      [JSON.stringify({ protocolVersion: "99.0", path: "", cacheDir: "" }), ErrorCode.ProtocolVersionUnsupported],
      [JSON.stringify({ protocolVersion: "1.0", path: "missing", cacheDir: "" }), ErrorCode.InvalidProject],
    ]) {
      try {
        binding.cacheSample(request!);
        expect.unreachable("invalid cache request succeeded");
      } catch (error) {
        expect(JSON.parse((error as Error).message)).toMatchObject({ code });
      }
    }
  });
  it("rejects unrepresentable Ogg frame positions before opening the input", () => {
    for (const field of ["startFrame", "frames"] as const) {
      for (const value of [1.25, Number.MAX_SAFE_INTEGER + 1, NaN, Infinity, -1n, 1n << 64n]) {
        const options = { path: "never-open.wav", output: "never-create.ogg", [field]: value };
        expect(() => encodeOggVorbis(options)).toThrow(
          expect.objectContaining({ code: ErrorCode.InvalidProject, details: { path: field } }),
        );
      }
    }
  });
  it("encodes a frame range to Ogg Vorbis that reads back at its exact length", () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-ogg-"));
    const input = join(dir, "tone.wav");
    toneWav(input, 30_000);
    const info = encodeOggVorbis({
      path: input,
      output: join(dir, "tone.ogg"),
      quality: 0.3,
      startFrame: 500,
      frames: 22_050,
    });
    expect(info).toMatchObject({ format: "ogg", frames: "22050", channels: 2, sampleRate: 44_100 });
    expect(inspectSample(info.path)).toMatchObject({ format: "ogg", frames: "22050" });
    const again = encodeOggVorbis({
      path: input,
      output: join(dir, "again.ogg"),
      quality: 0.3,
      startFrame: 500,
      frames: 22_050,
    });
    expect(again.sha256).toBe(info.sha256);
  });
  it("rejects an export range outside the input before writing", () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-ogg-"));
    const input = join(dir, "tone.wav");
    toneWav(input, 1_000);
    expect(() => encodeOggVorbis({ path: input, output: join(dir, "x.ogg"), startFrame: 900, frames: 200 })).toThrow(
      expect.objectContaining({ code: ErrorCode.InvalidProject }),
    );
    expect(() => encodeOggVorbis({ path: input, output: join(dir, "x.ogg"), quality: 2 })).toThrow(
      expect.objectContaining({ code: ErrorCode.InvalidProject }),
    );
  });
});
