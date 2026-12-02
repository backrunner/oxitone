import { multisampler, Project } from "@oxitone/core";
import { ErrorCode, OxitoneError, multisamplerOptionsSchema, type InstrumentRef } from "@oxitone/protocol";
import { requireManifest } from "./cache.js";
import { buildDrumkitSoundpackInstrument } from "./drumkit.js";
import { prepareSoundpackRegions } from "./resolve-samples.js";
import type {
  DrumKitInstrumentOptions,
  DrumKitSoundpackId,
  PianoSoundpackId,
  PianoStyle,
  SoundpackId,
  SoundpackInstrumentOptions,
} from "./types.js";

const PIANO_STYLES: Readonly<Record<PianoStyle, PianoSoundpackId>> = {
  grand: "steinway-grand",
  "concert-grand": "steinway-grand",
  "steinway-grand": "steinway-grand",
  salamander: "salamander-grand",
  "salamander-grand": "salamander-grand",
  upright: "living-room-upright",
  "living-room-upright": "living-room-upright",
  "studio-upright": "studio-upright",
  soft: "una-corda-soft",
  "una-corda": "una-corda-soft",
  "una-corda-soft": "una-corda-soft",
  felt: "felt-piano",
  "felt-piano": "felt-piano",
  vintage: "vintage-upright",
  "honky-tonk": "vintage-upright",
  "vintage-upright": "vintage-upright",
  electric: "fm-electric-piano",
  fm: "fm-electric-piano",
  "fm-electric-piano": "fm-electric-piano",
};

/** Build a native `oxitone.multisampler@1.0.0` or `oxitone.drumkit@1.0.0` instrument backed by a local soundpack cache. */
export function soundpackInstrument(
  project: Project,
  id: DrumKitSoundpackId,
  options?: DrumKitInstrumentOptions,
): InstrumentRef;
export function soundpackInstrument(
  project: Project,
  id: Exclude<SoundpackId, DrumKitSoundpackId>,
  options?: SoundpackInstrumentOptions,
): InstrumentRef;
export function soundpackInstrument(
  project: Project,
  id: SoundpackId,
  options?: SoundpackInstrumentOptions | DrumKitInstrumentOptions,
): InstrumentRef;
export function soundpackInstrument(
  project: Project,
  id: SoundpackId,
  options: SoundpackInstrumentOptions | DrumKitInstrumentOptions = {},
): InstrumentRef {
  if (!(project instanceof Project)) {
    throw new OxitoneError(ErrorCode.InvalidProject, "soundpackInstrument requires a Project instance");
  }
  if (typeof options !== "object" || options === null) {
    throw new OxitoneError(ErrorCode.InvalidProject, "soundpack options must be an object");
  }
  const manifest = requireManifest(id);
  if (manifest.engine === "drumkit") {
    return buildDrumkitSoundpackInstrument(project, manifest, options as DrumKitInstrumentOptions);
  }
  const {
    cacheDir: rawCacheDir,
    keyRange: rawKeyRange,
    verifyOnDisk,
    ...rawOverrides
  } = options as SoundpackInstrumentOptions;
  const parsedResult = multisamplerOptionsSchema.safeParse(rawOverrides);
  if (!parsedResult.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid ${id} options`, {
      details: { path: `${id}.options` },
    });
  }
  const parsedOverrides = parsedResult.data;
  const { clipped, samples } = prepareSoundpackRegions(project, manifest, rawCacheDir, rawKeyRange, verifyOnDisk);

  const amp = { ...manifest.defaults.amp, ...parsedOverrides.amp };
  const merged = {
    ...manifest.defaults,
    ...parsedOverrides,
    ...(Object.keys(amp).length > 0 ? { amp } : {}),
  };

  return multisampler(
    clipped.map(({ spec, keyRange }) => ({
      sample: samples.get(spec.file)!,
      rootKey: spec.rootKey,
      keyRange,
      velocityRange: [spec.velocityRange[0], spec.velocityRange[1]],
      gain: spec.gain,
    })),
    merged,
  );
}

/** Create a sampled piano `InstrumentRef` (grand, upright, una-corda soft, felt, vintage, or FM). */
export function piano(
  project: Project,
  style: PianoStyle = "grand",
  options: SoundpackInstrumentOptions = {},
): InstrumentRef {
  const id = PIANO_STYLES[style];
  if (!id) throw new OxitoneError(ErrorCode.InvalidProject, `unknown piano style: ${String(style)}`);
  return soundpackInstrument(project, id, options);
}
