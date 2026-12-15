import { BASS_LEAD_PRESETS } from "./essentials/bass-lead.js";
import { PAD_KEYS_PRESETS } from "./essentials/pad-keys.js";
import { KEY_SOUNDS } from "./roles/keys.js";
import { BASS_SOUNDS } from "./roles/basses.js";
import { SUB_SOUNDS } from "./roles/subs.js";
import { PLUCK_SOUNDS } from "./roles/plucks.js";
import { LEAD_SOUNDS } from "./roles/leads.js";
import { CHORD_SOUNDS } from "./roles/chords.js";
import { SYNTH_SOUNDS } from "./roles/synths.js";
import { DROP_BASSES } from "./club/drop-basses.js";
import { REACTOR } from "./club/reactor.js";
import { CLUB_SUBS } from "./club/subs.js";
import { HOUSE_ENGINES } from "./club/house-engines.js";
import { FESTIVAL_LEADS } from "./club/festival-leads.js";
import { FESTIVAL_KEYS } from "./club/festival-keys.js";
import { FESTIVAL_CHORDS } from "./club/festival-chords.js";
import { FESTIVAL_MOTION } from "./club/festival-motion.js";
import { LOFI } from "./genres/lofi.js";
import { DUBSTEP } from "./genres/dubstep.js";
import { BROSTEP } from "./genres/brostep.js";
import { HOUSE } from "./genres/house.js";
import { FUTURE_BASS } from "./genres/future-bass.js";
import type { WavetablePresetEntry, WavetablePresetId } from "./preset-types.js";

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
  ...LOFI,
  ...DUBSTEP,
  ...BROSTEP,
  ...HOUSE,
  ...FUTURE_BASS,
  ...KEY_SOUNDS,
  ...BASS_SOUNDS,
  ...SUB_SOUNDS,
  ...PLUCK_SOUNDS,
  ...LEAD_SOUNDS,
  ...CHORD_SOUNDS,
  ...SYNTH_SOUNDS,
  ...HOUSE_ENGINES,
  ...FESTIVAL_LEADS,
  ...FESTIVAL_KEYS,
  ...FESTIVAL_CHORDS,
  ...FESTIVAL_MOTION,
  ...DROP_BASSES,
  ...REACTOR,
  ...CLUB_SUBS,
};
