import { Project, type Sample } from "@oxitone/core";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { resolveSoundpackCacheDir, soundpackAssetPath, verifySoundpackFiles } from "./cache.js";
import type { SoundpackFileSpec, SoundpackManifest, SoundpackRegionSpec } from "./types.js";

const projectSamples = new WeakMap<Project, Map<string, Sample>>();

function validateKeyRange(
  keyRange: readonly [number, number] | undefined,
  fallback: readonly [number, number],
): readonly [number, number] {
  if (keyRange === undefined) return fallback;
  if (
    !Array.isArray(keyRange) ||
    keyRange.length !== 2 ||
    !Number.isInteger(keyRange[0]) ||
    !Number.isInteger(keyRange[1]) ||
    keyRange[0] < 0 ||
    keyRange[1] > 127 ||
    keyRange[0] > keyRange[1]
  ) {
    throw new OxitoneError(ErrorCode.InvalidProject, "soundpack keyRange must be [low, high] integers in 0..127");
  }
  return keyRange;
}

function getOrAddSample(project: Project, assetUri: string, file: SoundpackFileSpec): Sample {
  let cache = projectSamples.get(project);
  if (!cache) {
    cache = new Map();
    projectSamples.set(project, cache);
  }
  const key = `${assetUri}\0${file.sha256}\0${file.normalizePeakDb ?? ""}`;
  const existing = cache.get(key);
  if (existing && project.samples.includes(existing)) {
    return existing;
  }
  const sample = project.addSample({
    assetUri,
    sha256: file.sha256,
    format: file.format,
    sampleRate: file.sampleRate,
    channels: file.channels,
    frames: BigInt(file.frames),
    ...(file.normalizePeakDb === undefined ? {} : { edits: { normalize: { peakDb: file.normalizePeakDb } } }),
  });
  cache.set(key, sample);
  return sample;
}

export interface PreparedSoundpackRegions {
  readonly clipped: Array<{ spec: SoundpackRegionSpec; keyRange: [number, number] }>;
  readonly samples: Map<string, Sample>;
}

/** Validate key-range clipping, optional on-disk integrity, and deduplicate Project samples. */
export function prepareSoundpackRegions(
  project: Project,
  manifest: SoundpackManifest,
  rawCacheDir: string | undefined,
  rawKeyRange: readonly [number, number] | undefined,
  verifyOnDisk: boolean | undefined,
): PreparedSoundpackRegions {
  const cacheDir = resolveSoundpackCacheDir(rawCacheDir);
  const targetRange = validateKeyRange(rawKeyRange, manifest.keyRange);

  const clipped: Array<{ spec: SoundpackRegionSpec; keyRange: [number, number] }> = [];
  for (const region of manifest.regions) {
    const low = Math.max(targetRange[0], region.keyRange[0]);
    const high = Math.min(targetRange[1], region.keyRange[1]);
    if (low <= high) clipped.push({ spec: region, keyRange: [low, high] });
  }
  if (clipped.length === 0) {
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      `soundpack ${manifest.id} has no regions in keyRange [${targetRange[0]}, ${targetRange[1]}]`,
    );
  }

  const filesByName = new Map(manifest.files.map((f) => [f.file, f]));
  const referencedFiles: SoundpackFileSpec[] = [];
  const seenFiles = new Set<string>();
  for (const entry of clipped) {
    if (seenFiles.has(entry.spec.file)) continue;
    const file = filesByName.get(entry.spec.file);
    if (!file) {
      throw new OxitoneError(
        ErrorCode.InvalidProject,
        `manifest ${manifest.id} references missing file spec ${entry.spec.file}`,
      );
    }
    seenFiles.add(entry.spec.file);
    referencedFiles.push(file);
  }

  if (verifyOnDisk === true) {
    const check = verifySoundpackFiles(manifest, cacheDir, referencedFiles);
    if (!check.ok) {
      throw new OxitoneError(
        ErrorCode.AssetUnavailable,
        `soundpack ${manifest.id} is missing or corrupt in ${cacheDir}; run prepareSoundpack("${manifest.id}")`,
      );
    }
  }

  const samples = new Map<string, Sample>();
  for (const file of referencedFiles) {
    const assetUri = soundpackAssetPath(cacheDir, manifest.assetPackId, file.file);
    samples.set(file.file, getOrAddSample(project, assetUri, file));
  }
  return { clipped, samples };
}
