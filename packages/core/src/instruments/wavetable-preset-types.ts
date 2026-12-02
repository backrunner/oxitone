import type { WavetableOptions } from "@oxitone/protocol";

export interface SynthPresetSummary<Id extends string = string> {
  readonly id: Id;
  readonly name: string;
  readonly category:
    "lead" | "bass" | "pad" | "keys" | "pluck" | "organ" | "mallet" | "arp" | "fx" | "percussion" | "texture";
  readonly description: string;
}

export type WavetablePresetId =
  | "hypersawAnthem"
  | "serumPluck"
  | "neuroGrowlBass"
  | "reeseSubBass"
  | "acidSquelch303"
  | "hardSyncLead"
  | "metallicFmBass"
  | "vocalFormantPad"
  | "crystalGlassBell"
  | "westCoastFold"
  | "vintagePwmBrass"
  | "cyberArpSeq"
  | "dreamyKeys"
  | "subDrop808"
  | "evolvingHaloPad"
  | "hooverRaveLead";

export interface WavetablePresetEntry {
  readonly summary: SynthPresetSummary<WavetablePresetId>;
  readonly options: WavetableOptions;
  readonly level?: number;
}
