import { BASS_LEAD_PRESETS } from "./wavetable-preset-bass-lead.js";
import { PAD_KEYS_PRESETS } from "./wavetable-preset-pad-keys.js";
import type { WavetablePresetEntry, WavetablePresetId } from "./wavetable-preset-types.js";

export const WAVETABLE_PRESETS: Record<WavetablePresetId, WavetablePresetEntry> = {
  hypersawAnthem: BASS_LEAD_PRESETS.hypersawAnthem,
  serumPluck: PAD_KEYS_PRESETS.serumPluck,
  neuroGrowlBass: BASS_LEAD_PRESETS.neuroGrowlBass,
  reeseSubBass: BASS_LEAD_PRESETS.reeseSubBass,
  acidSquelch303: BASS_LEAD_PRESETS.acidSquelch303,
  hardSyncLead: BASS_LEAD_PRESETS.hardSyncLead,
  metallicFmBass: BASS_LEAD_PRESETS.metallicFmBass,
  vocalFormantPad: PAD_KEYS_PRESETS.vocalFormantPad,
  crystalGlassBell: PAD_KEYS_PRESETS.crystalGlassBell,
  westCoastFold: BASS_LEAD_PRESETS.westCoastFold,
  vintagePwmBrass: PAD_KEYS_PRESETS.vintagePwmBrass,
  cyberArpSeq: BASS_LEAD_PRESETS.cyberArpSeq,
  dreamyKeys: PAD_KEYS_PRESETS.dreamyKeys,
  subDrop808: BASS_LEAD_PRESETS.subDrop808,
  evolvingHaloPad: PAD_KEYS_PRESETS.evolvingHaloPad,
  hooverRaveLead: BASS_LEAD_PRESETS.hooverRaveLead,
};
