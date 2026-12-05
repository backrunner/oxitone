import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { InstrumentRef, PianoBank, Project } from "@oxitone/core";
import {
  drumKit,
  formatSoundpackCredits,
  getSoundpackManifest,
  prepareSoundpacks,
  soundpackInstrument,
  type SoundpackId,
} from "oxitone/soundpacks";
import { outputRoot } from "./paths.js";
import { pianoBank, preparePianos } from "./piano.js";

export const DEMO_SOUNDPACK_IDS: readonly SoundpackId[] = [
  "clean-electric-guitar",
  "violin-section-sustain",
  "cello-section-sustain",
  "concert-harp",
  "timpani",
  "synth-electro-kit",
  "vintage-rock-kit",
];

export interface SongAssets {
  readonly piano: PianoBank;
  readonly guitar: InstrumentRef;
  readonly violins: InstrumentRef;
  readonly cellos: InstrumentRef;
  readonly harp: InstrumentRef;
  readonly timpani: InstrumentRef;
  readonly electroKit: InstrumentRef;
  readonly rockKit: InstrumentRef;
}

export type SongAssetFactory = (project: Project) => SongAssets;

/** Multi-sampled pianos, orchestral strings, post-rock guitar, harp, timpani, and hybrid drumkits. */
export function defaultSongAssets(project: Project): SongAssets {
  return {
    piano: pianoBank(project),
    guitar: soundpackInstrument(project, "clean-electric-guitar", {
      keyRange: [48, 78],
      amp: { attack: 0.004, release: 0.55 },
    }),
    violins: soundpackInstrument(project, "violin-section-sustain", {
      keyRange: [57, 83],
      amp: { attack: 0.24, release: 0.85 },
    }),
    cellos: soundpackInstrument(project, "cello-section-sustain", {
      keyRange: [42, 64],
      amp: { attack: 0.22, release: 0.75 },
    }),
    harp: soundpackInstrument(project, "concert-harp", {
      keyRange: [54, 84],
      amp: { attack: 0.003, release: 0.9 },
    }),
    timpani: soundpackInstrument(project, "timpani", {
      keyRange: [38, 52],
      amp: { attack: 0.005, release: 0.8 },
    }),
    electroKit: drumKit(project, "synth-electro-kit", {
      kick: { level: 1.18, tune: -0.5, decay: 0.76 },
      snare: { level: 1.15, tune: 0.4, decay: 0.85 },
      hat: { level: 0.92, decay: 0.72 },
      perc: { level: 0.95 },
    }),
    rockKit: drumKit(project, "vintage-rock-kit", {
      keyRange: [37, 53],
      snare: { level: 1.15, tune: 1.2, decay: 0.88 },
      tom: { level: 1.12, tune: -0.5 },
      cymbal: { level: 0.92, decay: 0.85 },
    }),
  };
}

/** Explicit preparation only: verify/download Salamander piano and CC0 acoustic/drumkit soundpacks. */
export async function prepareSongAssets(): Promise<void> {
  await preparePianos();
  await prepareSoundpacks(DEMO_SOUNDPACK_IDS);
  const pianoCredits = await readFile(join(outputRoot, "CREDITS.txt"), "utf8");
  const manifests = DEMO_SOUNDPACK_IDS.map((id) => getSoundpackManifest(id));
  const fullCredits = `${pianoCredits}\n${formatSoundpackCredits(manifests)}\n`;
  await writeFile(join(outputRoot, "CREDITS.txt"), fullCredits);
}
