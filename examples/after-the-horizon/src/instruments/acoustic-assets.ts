import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { InstrumentRef, Project } from "@oxitone/core";
import {
  drumKit,
  formatSoundpackCredits,
  getSoundpackManifest,
  prepareSoundpacks,
  soundpackInstrument,
  type SoundpackId,
} from "oxitone/soundpacks";
import { outputRoot } from "../paths.js";
import { PIANO_SOUNDPACKS, songPianos, type SongPianos } from "./piano.js";

export const DEMO_SOUNDPACK_IDS: readonly SoundpackId[] = [
  PIANO_SOUNDPACKS.close,
  PIANO_SOUNDPACKS.hall,
  "clean-electric-guitar",
  "violin-section-sustain",
  "cello-section-sustain",
  "modern-edm-kit",
  "vintage-rock-kit",
  "world-percussion-kit",
];

export interface SongAssets {
  readonly pianos: SongPianos;
  readonly guitar: InstrumentRef;
  readonly violins: InstrumentRef;
  readonly cellos: InstrumentRef;
  /** Kick and backbeat snare of the EDM kit, tuned to the key. */
  readonly edmShells: InstrumentRef;
  /** The same kit untuned: clap, hats, toms, rim, ride and crash. */
  readonly edmKit: InstrumentRef;
  /** The recorded crash. */
  readonly rockKit: InstrumentRef;
  readonly handKit: InstrumentRef;
}

export type SongAssetFactory = (project: Project) => SongAssets;

/** Multi-sampled pianos, orchestral strings, picked guitar, an electronic kit and hand percussion. */
export function defaultSongAssets(project: Project): SongAssets {
  return {
    pianos: songPianos(project),
    guitar: soundpackInstrument(project, "clean-electric-guitar", {
      keyRange: [54, 73],
      amp: { attack: 0.004, release: 0.55 },
    }),
    violins: soundpackInstrument(project, "violin-section-sustain", {
      keyRange: [64, 81],
      amp: { attack: 0.24, release: 0.85 },
    }),
    cellos: soundpackInstrument(project, "cello-section-sustain", {
      keyRange: [48, 57],
      amp: { attack: 0.22, release: 0.75 },
    }),
    // The kick settles on 64 Hz and the snare body on 158 Hz. Tuned, they sit on C#2 and F#3:
    // the fifth and the tonic of F# minor.
    edmShells: drumKit(project, "modern-edm-kit", {
      keyRange: [36, 38],
      kick: { tune: 1.35 },
      snare: { tune: 2.75 },
    }),
    edmKit: drumKit(project, "modern-edm-kit", { keyRange: [37, 57] }),
    // A key range registers every sample inside it. Only the crash is taken from this kit.
    rockKit: drumKit(project, "vintage-rock-kit", { keyRange: [49, 49], level: 2, cymbal: { decay: 0.72 } }),
    // Tambourine, castanets, bongos, congas and maracas: about 1 MB of recordings.
    handKit: drumKit(project, "world-percussion-kit", { keyRange: [54, 70] }),
  };
}

/** Explicit preparation only: verify or download the piano, acoustic and drumkit soundpacks. */
export async function prepareSongAssets(): Promise<void> {
  await prepareSoundpacks(DEMO_SOUNDPACK_IDS);
  const manifests = DEMO_SOUNDPACK_IDS.map((id) => getSoundpackManifest(id));
  await writeFile(join(outputRoot, "CREDITS.txt"), `${formatSoundpackCredits(manifests)}\n`);
}
