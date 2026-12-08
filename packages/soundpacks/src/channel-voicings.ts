import { Project, type Channel, type EffectRef } from "@oxitone/core";
import { channelSpecSchema, ErrorCode, OxitoneError } from "@oxitone/protocol";
import { requireManifest } from "./cache.js";
import { resolveDrumKitId } from "./drumkit.js";
import { buildSoundpackEffects } from "./effect-chains.js";
import { soundpackInstrument } from "./instrument.js";
import type {
  AddDrumChannelOptions,
  AddSoundpackChannelOptions,
  DrumKitSoundpackId,
  DrumKitStyle,
  SoundpackId,
} from "./types.js";

const channelPrecheckSchema = channelSpecSchema.pick({
  name: true,
  level: true,
  pan: true,
  mixerChannelId: true,
  effectChain: true,
});

/** Return the curated built-in insert effect chain for a soundpack preset. */
export function soundpackEffects(id: SoundpackId): EffectRef[] {
  requireManifest(id);
  return buildSoundpackEffects(id);
}

/** Add a ready-to-compose Channel with a soundpack instrument and matching insert effects. */
export function addSoundpackChannel(project: Project, id: DrumKitSoundpackId, options?: AddDrumChannelOptions): Channel;
export function addSoundpackChannel(
  project: Project,
  id: Exclude<SoundpackId, DrumKitSoundpackId>,
  options?: AddSoundpackChannelOptions,
): Channel;
export function addSoundpackChannel(
  project: Project,
  id: SoundpackId,
  options?: AddSoundpackChannelOptions | AddDrumChannelOptions,
): Channel;
export function addSoundpackChannel(
  project: Project,
  id: SoundpackId,
  options: AddSoundpackChannelOptions | AddDrumChannelOptions = {},
): Channel {
  if (!(project instanceof Project)) {
    throw new OxitoneError(ErrorCode.InvalidProject, "addSoundpackChannel requires a Project instance");
  }
  if (typeof options !== "object" || options === null) {
    throw new OxitoneError(ErrorCode.InvalidProject, "addSoundpackChannel options must be an object");
  }
  const manifest = requireManifest(id);
  const { name, level, pan, mixerChannelId, effectChain, ...instrumentOptions } = options;
  const resolvedLevel = level ?? manifest.channelLevel ?? 1;
  const resolvedPan = pan ?? 0;
  const resolvedEffects = effectChain ?? soundpackEffects(id);
  const precheck = channelPrecheckSchema.safeParse({
    ...(name === undefined ? {} : { name }),
    level: resolvedLevel,
    pan: resolvedPan,
    mixerChannelId: mixerChannelId ?? project.master.id,
    effectChain: resolvedEffects,
  });
  if (!precheck.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid channel options for ${id}`);
  }
  if (mixerChannelId !== undefined) {
    project.requireMixerChannel(mixerChannelId);
  }
  const instrument = soundpackInstrument(project, id, instrumentOptions);
  return project.addChannel({
    name: name ?? manifest.name,
    instrument,
    effectChain: resolvedEffects,
    level: resolvedLevel,
    pan: resolvedPan,
    ...(mixerChannelId === undefined ? {} : { mixerChannelId }),
  });
}

/** Add a ready-to-compose Channel backed by one of the 9 sampled `oxitone.drumkit` soundpacks. */
export function addDrumChannel(
  project: Project,
  style: DrumKitStyle = "studio-jazz-kit",
  options: AddDrumChannelOptions = {},
): Channel {
  return addSoundpackChannel(project, resolveDrumKitId(style), options);
}
