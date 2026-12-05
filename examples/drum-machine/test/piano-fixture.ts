import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { drumkit, multisampler, type PianoBank, type Project } from "@oxitone/core";
import type { SongAssets } from "../src/full/acoustic-assets.js";

/** Small deterministic recorded-asset stand-in; no network or audio devices in CI. */
export function fixturePiano(directory: string) {
  return (project: Project): PianoBank => ({
    keyRange: [21, 108],
    layers: Array.from({ length: 4 }, (_, layer) => {
      const frames = 48000,
        wav = Buffer.alloc(44 + frames * 2);
      wav.write("RIFF");
      wav.writeUInt32LE(wav.length - 8, 4);
      wav.write("WAVEfmt ", 8);
      wav.writeUInt32LE(16, 16);
      wav.writeUInt16LE(1, 20);
      wav.writeUInt16LE(1, 22);
      wav.writeUInt32LE(48000, 24);
      wav.writeUInt32LE(96000, 28);
      wav.writeUInt16LE(2, 32);
      wav.writeUInt16LE(16, 34);
      wav.write("data", 36);
      wav.writeUInt32LE(frames * 2, 40);
      for (let i = 0; i < frames; i++)
        wav.writeInt16LE(
          Math.round(32767 * 0.04 * 2 ** layer * Math.sin((2 * Math.PI * (220 + layer * 110) * i) / 48000)),
          44 + i * 2,
        );
      const path = join(directory, `piano-layer-${layer}.wav`);
      writeFileSync(path, wav);
      return [
        {
          rootKey: 60,
          sample: project.addSample({
            assetUri: path,
            format: "wav",
            sha256: createHash("sha256").update(wav).digest("hex"),
            frames,
            channels: 1,
            sampleRate: 48000,
          }),
        },
      ];
    }),
  });
}

/** Deterministic offline stand-in for full-song compilation tests without external cache downloads. */
export function fixtureSongAssets(directory: string) {
  const makePiano = fixturePiano(directory);
  return (project: Project): SongAssets => {
    const piano = makePiano(project);
    const tone = piano.layers[1]![0]!.sample;
    const region = [{ sample: tone, rootKey: 60, keyRange: [0, 127] as [number, number] }];
    const kit = drumkit([
      { sample: tone, rootKey: 36, keyRange: [35, 36], role: "kick" },
      { sample: tone, rootKey: 38, keyRange: [37, 40], role: "snare" },
      { sample: tone, rootKey: 41, keyRange: [41, 41], role: "tom" },
      { sample: tone, rootKey: 42, keyRange: [42, 42], role: "hat", chokeGroup: 1 },
      { sample: tone, rootKey: 45, keyRange: [43, 45], role: "tom" },
      { sample: tone, rootKey: 46, keyRange: [46, 46], role: "hat", chokeGroup: 1 },
      { sample: tone, rootKey: 48, keyRange: [47, 48], role: "tom" },
      { sample: tone, rootKey: 49, keyRange: [49, 49], role: "cymbal" },
      { sample: tone, rootKey: 50, keyRange: [50, 50], role: "tom" },
      { sample: tone, rootKey: 51, keyRange: [51, 82], role: "cymbal" },
    ]);
    return {
      piano,
      guitar: multisampler(region),
      violins: multisampler(region),
      cellos: multisampler(region),
      harp: multisampler(region),
      timpani: multisampler(region),
      electroKit: kit,
      rockKit: kit,
    };
  };
}
