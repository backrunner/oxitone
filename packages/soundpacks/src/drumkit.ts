import { drumkit, Project } from "@oxitone/core";
import {
  drumkitOptionsSchema,
  drumPadRoles,
  ErrorCode,
  OxitoneError,
  type DrumkitOptions,
  type InstrumentRef,
} from "@oxitone/protocol";
import { requireManifest } from "./cache.js";
import { prepareSoundpackRegions } from "./resolve-samples.js";
import type { DrumKitInstrumentOptions, DrumKitSoundpackId, DrumKitStyle, SoundpackManifest } from "./types.js";

const DRUMKIT_STYLES: Readonly<Record<DrumKitStyle, DrumKitSoundpackId>> = {
  "studio-jazz-kit": "studio-jazz-kit",
  studio: "studio-jazz-kit",
  jazz: "studio-jazz-kit",
  acoustic: "studio-jazz-kit",
  "lofi-acoustic-kit": "lofi-acoustic-kit",
  lofi: "lofi-acoustic-kit",
  "vintage-rock-kit": "vintage-rock-kit",
  rock: "vintage-rock-kit",
  vintage: "vintage-rock-kit",
  "modern-rock-kit": "modern-rock-kit",
  "modern-rock": "modern-rock-kit",
  naked: "modern-rock-kit",
  "brush-indie-kit": "brush-indie-kit",
  brush: "brush-indie-kit",
  indie: "brush-indie-kit",
  "analog-808-kit": "analog-808-kit",
  "808": "analog-808-kit",
  analog: "analog-808-kit",
  "synth-electro-kit": "synth-electro-kit",
  synth: "synth-electro-kit",
  electro: "synth-electro-kit",
  "world-percussion-kit": "world-percussion-kit",
  world: "world-percussion-kit",
  latin: "world-percussion-kit",
  "modern-edm-kit": "modern-edm-kit",
  edm: "modern-edm-kit",
  modern: "modern-edm-kit",
};

export function resolveDrumKitId(style: DrumKitStyle): DrumKitSoundpackId {
  const id = DRUMKIT_STYLES[style];
  if (!id) throw new OxitoneError(ErrorCode.InvalidProject, `unknown drumkit style: ${String(style)}`);
  return id;
}

/** Build a native `oxitone.drumkit@1.0.0` instrument backed by a local drumkit soundpack cache. */
export function buildDrumkitSoundpackInstrument(
  project: Project,
  manifest: SoundpackManifest,
  options: DrumKitInstrumentOptions = {},
): InstrumentRef {
  if (!(project instanceof Project)) {
    throw new OxitoneError(ErrorCode.InvalidProject, "drumKit requires a Project instance");
  }
  if (typeof options !== "object" || options === null) {
    throw new OxitoneError(ErrorCode.InvalidProject, "drumKit options must be an object");
  }
  const { cacheDir: rawCacheDir, keyRange: rawKeyRange, verifyOnDisk, ...rawOverrides } = options;
  const parsedResult = drumkitOptionsSchema.safeParse(rawOverrides);
  if (!parsedResult.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid ${manifest.id} options`, {
      details: { path: `${manifest.id}.options` },
    });
  }
  const parsedOverrides = parsedResult.data;
  const { clipped, samples } = prepareSoundpackRegions(project, manifest, rawCacheDir, rawKeyRange, verifyOnDisk);

  const merged: DrumkitOptions = { ...manifest.drumDefaults, ...parsedOverrides };
  for (const role of drumPadRoles) {
    const defGroup = manifest.drumDefaults?.[role];
    const ovGroup = parsedOverrides[role];
    if (defGroup || ovGroup) {
      (merged as Record<string, unknown>)[role] = { ...defGroup, ...ovGroup };
    }
  }

  return drumkit(
    clipped.map(({ spec, keyRange }) => ({
      sample: samples.get(spec.file)!,
      rootKey: spec.rootKey,
      keyRange,
      velocityRange: [spec.velocityRange[0], spec.velocityRange[1]],
      ...(spec.role === undefined ? {} : { role: spec.role }),
      gain: spec.gain,
      ...(spec.pan === undefined ? {} : { pan: spec.pan }),
      ...(spec.tuneSemitones === undefined ? {} : { tuneSemitones: spec.tuneSemitones }),
      ...(spec.chokeGroup === undefined ? {} : { chokeGroup: spec.chokeGroup }),
    })),
    merged,
  );
}

/** Create a sampled `oxitone.drumkit@1.0.0` `InstrumentRef` for one of the 9 curated kits. */
export function drumKit(
  project: Project,
  style: DrumKitStyle = "studio-jazz-kit",
  options: DrumKitInstrumentOptions = {},
): InstrumentRef {
  const id = resolveDrumKitId(style);
  return buildDrumkitSoundpackInstrument(project, requireManifest(id), options);
}
