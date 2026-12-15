export type WavetableGenre =
  "lofi" | "dubstep" | "brostep" | "house" | "progressiveHouse" | "futureHouse" | "futureBass";

export interface SynthPresetSummary<Id extends string = string> {
  readonly id: Id;
  readonly name: string;
  readonly category:
    | "lead"
    | "bass"
    | "pad"
    | "keys"
    | "sub"
    | "chord"
    | "synth"
    | "pluck"
    | "organ"
    | "mallet"
    | "arp"
    | "fx"
    | "percussion"
    | "texture";
  readonly description: string;
  readonly genre?: WavetableGenre;
  readonly macroNames?: readonly [string, string, string, string];
}
