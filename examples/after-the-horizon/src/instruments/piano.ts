import { multisampler, type InstrumentRef, type Project, type Sample, type SampleRegion } from "@oxitone/core";
import type { SampleEditSpec } from "@oxitone/protocol";
import {
  getSoundpackManifest,
  resolveSoundpackCacheDir,
  soundpackAssetPath,
  type SoundpackId,
} from "oxitone/soundpacks";
import { CLOSE_TRIM_DB, HALL_TRIM_DB, SUM_TRIM_DB, type Dynamic, type RootTrims } from "./piano-levels.js";
import { PIANO_TUNING_CENTS } from "./piano-tuning.js";

/**
 * One Yamaha C3, recorded at the same moment by a close pair over the strings and by a Decca tree
 * in the hall. Both packs hold the same strokes, so a note played on both is one performance
 * heard from two distances.
 */
export const PIANO_SOUNDPACKS = { close: "pop-grand", hall: "concert-hall-grand" } as const;

/**
 * The longest piano note of the score lasts 3.2 s and its damper releases in 0.6 s, so no note ever
 * plays a recording past 4 s. Each recording is cut 6 s after the start its manifest gives and fades
 * out over its last 1.5 s, which lets the Wasm build hold all five dynamics of both pairs inside its
 * 1 GiB.
 */
const KEEP_SECONDS = 6,
  FADE_SECONDS = 1.5;

/**
 * The manifests raise the softest dynamic by 10.5 dB, and a region may raise a recording by 12 dB at
 * most, while the hall pair asks up to 7.8 dB more for some roots. The regions play 9 dB lower
 * than the manifests and trims ask, and each microphone channel adds the 9 dB back.
 */
export const REGION_HEADROOM_DB = 9;

/**
 * Velocities that play each recorded dynamic, keyed by the lowest velocity the manifests give it.
 * A pop piano is played into the keys: the hands of the score, written between 0.4 and 0.66, play
 * the second and third dynamics instead of the dull pianissimo, and the melody the fourth from 0.79
 * and the loudest from 0.91.
 */
export const VELOCITY_CURVE: Readonly<Record<Dynamic, readonly [number, number]>> = {
  1: [1, 44],
  60: [45, 74],
  90: [75, 99],
  106: [100, 115],
  120: [116, 127],
};

/** Within one recorded dynamic, velocity still shades the level a little. */
const VELOCITY_SENSITIVITY = 0.35;

/** The two microphone positions of one piano. A track plays both. */
export interface PianoMicrophones {
  readonly close: InstrumentRef;
  readonly hall: InstrumentRef;
}

export interface SongPianos {
  /** The middle register, with a slower attack and a longer damper release. */
  readonly soft: PianoMicrophones;
  /** Both hands and the melody of the bridge. */
  readonly grand: PianoMicrophones;
}

type Keys = readonly [low: number, high: number];

/** The pair's own trim and the trim both pairs share, for one recorded root of one dynamic. */
const trim = (own: RootTrims, dynamic: number, root: number) =>
  (own[dynamic as Dynamic][root] ?? 0) + (SUM_TRIM_DB[dynamic as Dynamic][root] ?? 0);

type SoundpackFile = ReturnType<typeof getSoundpackManifest>["files"][number];

/**
 * The manifest's own edits of a recording (its start, DC, declipping, peak and fades), cut at
 * `KEEP_SECONDS` after its start. The engine trims before it normalizes, so the peak is that of
 * the part that plays.
 */
function edits(file: SoundpackFile): SampleEditSpec {
  const start = BigInt(file.startFrame ?? 0),
    end = BigInt(file.endFrame ?? file.frames),
    keep = start + BigInt(Math.round(KEEP_SECONDS * file.sampleRate)),
    cut = end > keep;
  const fadeOut = cut ? Math.round(FADE_SECONDS * file.sampleRate) : (file.fadeOutFrames ?? 0);
  return {
    ...(start > 0n && { startFrame: start.toString() }),
    ...((cut || file.endFrame !== undefined) && { endFrame: (cut ? keep : end).toString() }),
    ...(file.removeDc && { removeDc: true }),
    ...(file.declip && { declip: true }),
    ...(file.normalizePeakDb !== undefined && { normalize: { peakDb: file.normalizePeakDb } }),
    ...((file.fadeInFrames ?? 0) > 0 && { fadeIn: { lengthFrames: String(file.fadeInFrames), curve: "linear" } }),
    ...(fadeOut > 0 && { fadeOut: { lengthFrames: String(fadeOut), curve: "equalPower" } }),
  };
}

function microphone(project: Project, id: SoundpackId, trimDb: RootTrims) {
  const manifest = getSoundpackManifest(id);
  const cacheDir = resolveSoundpackCacheDir();
  const files = new Map(manifest.files.map((file) => [file.file, file]));
  const samples = new Map<string, Sample>();
  const sample = (name: string) => {
    const file = files.get(name);
    if (!file) throw new Error(`${id} lists no file ${name}`);
    let added = samples.get(name);
    if (!added) {
      added = project.addSample({
        assetUri: soundpackAssetPath(cacheDir, manifest.assetPackId, name),
        sha256: file.sha256,
        format: file.format,
        sampleRate: file.sampleRate,
        channels: file.channels,
        frames: BigInt(file.frames),
        edits: edits(file),
      });
      samples.set(name, added);
    }
    return added;
  };
  /** Every recorded dynamic inside a key range, each answering to its own velocities. */
  return ([low, high]: Keys): SampleRegion[] =>
    manifest.regions
      .filter((region) => region.keyRange[0] <= high && region.keyRange[1] >= low)
      .map((region) => ({
        sample: sample(region.file),
        rootKey: region.rootKey,
        gain: region.gain * 10 ** ((trim(trimDb, region.velocityRange[0], region.rootKey) - REGION_HEADROOM_DB) / 20),
        tuneCents: -(PIANO_TUNING_CENTS[region.rootKey] ?? 0),
        keyRange: [Math.max(low, region.keyRange[0]), Math.min(high, region.keyRange[1])] as [number, number],
        velocityRange: [...VELOCITY_CURVE[region.velocityRange[0] as Dynamic]] as [number, number],
      }));
}

/**
 * Both pianos load the five recorded dynamics of the keys their scores play, so a light touch
 * sounds soft and a firm one bright. Both microphone pairs load the same regions.
 */
export function songPianos(project: Project): SongPianos {
  const piano = (regions: ReturnType<typeof microphone>) => ({
    soft: multisampler(regions([40, 76]), {
      velocitySensitivity: VELOCITY_SENSITIVITY,
      amp: { attack: 0.004, decay: 0, sustain: 1, release: 0.62 },
    }),
    grand: multisampler(regions([37, 83]), {
      velocitySensitivity: VELOCITY_SENSITIVITY,
      amp: { attack: 0.002, decay: 0, sustain: 1, release: 0.55 },
    }),
  });
  const close = piano(microphone(project, PIANO_SOUNDPACKS.close, CLOSE_TRIM_DB)),
    hall = piano(microphone(project, PIANO_SOUNDPACKS.hall, HALL_TRIM_DB));
  return { soft: { close: close.soft, hall: hall.soft }, grand: { close: close.grand, hall: hall.grand } };
}
