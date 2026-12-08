import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { drumkit, Pattern, Project } from "@oxitone/core";
import { addDrumChannel, drumKit, getSoundpackManifest, soundpackEffects } from "../src/index.js";

function buildMonoWav(sampleRate: number, frames: number, amplitudeAt: (i: number) => number): Buffer {
  const buf = Buffer.alloc(44 + frames * 2);
  buf.write("RIFF", 0, "ascii");
  buf.writeUInt32LE(36 + frames * 2, 4);
  buf.write("WAVE", 8, "ascii");
  buf.write("fmt ", 12, "ascii");
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(sampleRate * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write("data", 36, "ascii");
  buf.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i++) {
    const clamped = Math.max(-1, Math.min(1, amplitudeAt(i)));
    buf.writeInt16LE(Math.round(clamped * 32767), 44 + i * 2);
  }
  return buf;
}

function readFloatDataFrames(wav: Buffer): Float32Array {
  let offset = 12;
  while (offset + 8 <= wav.length) {
    const tag = wav.toString("ascii", offset, offset + 4);
    const size = wav.readUInt32LE(offset + 4);
    if (tag === "data") {
      const slice = wav.subarray(offset + 8, offset + 8 + size);
      const samples = new Float32Array(slice.byteLength / 4);
      for (let i = 0; i < samples.length; i++) samples[i] = slice.readFloatLE(i * 4);
      return samples;
    }
    offset += 8 + size + (size % 2);
  }
  throw new Error("missing data chunk");
}

function maxAbsRange(samples: Float32Array, startFrame: number, endFrame: number): number {
  let peak = 0;
  const start = Math.max(0, startFrame * 2);
  const end = Math.min(samples.length, endFrame * 2);
  for (let i = start; i < end; i++) peak = Math.max(peak, Math.abs(samples[i]!));
  return peak;
}

describe("soundpack drumkit builders and engine rendering", () => {
  it("builds oxitone.drumkit instruments and channels via drumKit and addDrumChannel aliases", () => {
    const project = new Project({ name: "Drums", seed: 42 });
    const mockOpts = { cacheDir: "/tmp/oxitone-sp-mock" };
    const aliases = [
      ["brush", "brush-indie-kit"],
      ["808", "analog-808-kit"],
      ["world", "world-percussion-kit"],
      ["studio", "studio-jazz-kit"],
      ["lofi", "lofi-acoustic-kit"],
      ["rock", "vintage-rock-kit"],
      ["modern-rock", "modern-rock-kit"],
      ["synth", "synth-electro-kit"],
      ["edm", "modern-edm-kit"],
    ] as const;

    for (const [alias, expectedId] of aliases) {
      const ref = drumKit(project, alias, {
        ...mockOpts,
        tone: 0.2,
        kick: { level: 1.15, decay: 0.9 },
        hat: { decay: 0.4 },
      });
      expect(ref.pluginId).toBe("oxitone.drumkit");
      expect(ref.parameters["kick.level"]).toBe(1.15);
      expect(ref.parameters["hat.decay"]).toBe(0.4);
      const ch = addDrumChannel(project, alias, { ...mockOpts, level: 0.9 });
      expect(ch.name).toBe(getSoundpackManifest(expectedId).name);
      expect(ch.instrument.pluginId).toBe("oxitone.drumkit");
      expect(ch.effectChain.map((fx) => ({ pluginId: fx.pluginId, parameters: fx.parameters, mix: fx.mix }))).toEqual(
        soundpackEffects(expectedId).map((fx) => ({ pluginId: fx.pluginId, parameters: fx.parameters, mix: fx.mix })),
      );
    }
  });

  it("renders oxitone.drumkit offline with choke group cut and oneshot tail retention", async () => {
    const dir = await mkdtemp(join(tmpdir(), "oxitone-drumkit-e2e-"));
    try {
      const sampleRate = 48000;
      const frames = 24000;
      const longTone = buildMonoWav(sampleRate, frames, (i) => 0.7 * Math.sin((2 * Math.PI * 220 * i) / sampleRate));
      const clickWave = buildMonoWav(sampleRate, 480, (i) => (i < 48 ? 0.5 : 0));
      const tonePath = join(dir, "long-tone.wav");
      const clickPath = join(dir, "choke-click.wav");
      await writeFile(tonePath, longTone);
      await writeFile(clickPath, clickWave);

      const renderScene = async (chokeOpenHat: boolean): Promise<Float32Array> => {
        const project = new Project({ name: "DrumChoke", sampleRate }).setTempo(120);
        const toneSample = project.addSample({
          assetUri: tonePath,
          sha256: createHash("sha256").update(longTone).digest("hex"),
          sampleRate,
          channels: 1,
          format: "wav",
          frames,
        });
        const clickSample = project.addSample({
          assetUri: clickPath,
          sha256: createHash("sha256").update(clickWave).digest("hex"),
          sampleRate,
          channels: 1,
          format: "wav",
          frames: 480,
        });
        const kit = drumkit(
          [
            { sample: toneSample, rootKey: 36, role: "kick", chokeGroup: 0 },
            { sample: toneSample, rootKey: 46, role: "hat", chokeGroup: chokeOpenHat ? 1 : 0 },
            { sample: clickSample, rootKey: 42, role: "hat", chokeGroup: 1 },
          ],
          { playMode: "oneshot", attack: 0, decay: 1 },
        );
        const track = project.addTrack().use(project.addChannel({ instrument: kit }));
        track
          .add(
            new Pattern({
              lengthBeats: 2,
              notes: [
                // Short 0.02-beat note should still ring out under oneshot mode
                { pitch: 36, start: 0, duration: 0.02, velocity: 0.9 },
                // Open hat at beat 1.0 (0.5 s), then closed hat choke at beat 1.2 (0.6 s)
                { pitch: 46, start: 1, duration: 0.05, velocity: 0.9 },
                { pitch: 42, start: 1.2, duration: 0.05, velocity: 0.9 },
              ],
            }),
          )
          .at({ bar: 1 });
        const outPath = join(dir, chokeOpenHat ? "choked.wav" : "free.wav");
        await project.renderWav({
          path: outPath,
          end: { seconds: 1 },
          tailSeconds: 0,
          bitDepth: "float32",
          dither: "none",
        });
        return readFloatDataFrames(await readFile(outPath));
      };

      const choked = await renderScene(true);
      const unchoked = await renderScene(false);
      // Kick at t=0 continues ringing at 0.25s..0.45s despite 0.02 beat duration (oneshot)
      expect(maxAbsRange(choked, 12000, 21600)).toBeGreaterThan(0.15);
      // Open hat at t=0.5s gets choked at t=0.6s -> quiet after 5ms fade by t=0.65s..0.95s
      expect(maxAbsRange(unchoked, 31200, 45600)).toBeGreaterThan(0.15);
      expect(maxAbsRange(choked, 31200, 45600)).toBeLessThan(0.01);
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });
});
