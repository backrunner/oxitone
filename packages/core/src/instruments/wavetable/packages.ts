import type { SynthPresetSummary, WavetableGenre } from "../preset-summary.js";
import type { WavetablePresetId } from "./preset-types.js";

export const WAVETABLE_ROLES = Object.freeze(["key", "bass", "sub", "pluck", "lead", "chord", "synth"] as const);
export type WavetableRole = (typeof WAVETABLE_ROLES)[number];

export const packages = {
  paperRoom: {
    name: "Paper Room",
    genre: "lofi",
    description: "Worn keys, soft transients and unstable tape textures.",
  },
  tidalGrid: {
    name: "Tidal Grid",
    genre: "dubstep",
    description: "Syncopated motion, hollow basses and suspended harmonies.",
  },
  criticalMass: {
    name: "Critical Mass",
    genre: "dubstep",
    description: "Dark tearout, metallic impacts, grinding bass and ominous chords.",
  },
  ironArc: { name: "Iron Arc", genre: "brostep", description: "Metallic attacks, vowel changes and sharp sync leads." },
  nightBus: { name: "Night Bus", genre: "house", description: "Short bass notes, organ stabs and offbeat chords." },
  highline: {
    name: "Highline",
    genre: "progressiveHouse",
    description: "Festival saw leads, moving harmony, layered plucks and offbeat bass.",
  },
  chromeBounce: {
    name: "Chrome Bounce",
    genre: "futureHouse",
    description: "Elastic bass strikes, syncopated stabs and bent leads.",
  },
  openSky: {
    name: "Open Sky",
    genre: "futureBass",
    description: "Wide stacks, moving chord voicings and crystalline plucks.",
  },
  essentials: { name: "Essentials", genre: undefined, description: "The original cross-genre factory collection." },
} as const;
export type WavetablePackageId = keyof typeof packages;
const defaults = {
  lofi: "paperRoom",
  dubstep: "tidalGrid",
  brostep: "ironArc",
  house: "nightBus",
  progressiveHouse: "highline",
  futureHouse: "chromeBounce",
  futureBass: "openSky",
} as const satisfies Record<WavetableGenre, WavetablePackageId>;
export type WavetableSound = SynthPresetSummary<WavetablePresetId> & {
  readonly packageId: WavetablePackageId;
  readonly role: WavetableRole;
};
export interface WavetablePresetPackage {
  readonly id: WavetablePackageId;
  readonly version: 1;
  readonly genre?: WavetableGenre;
  readonly name: string;
  readonly description: string;
  readonly count: number;
  readonly roles: Readonly<Record<WavetableRole, number>>;
}
export interface WavetablePresetFilter {
  packageId?: WavetablePackageId;
  genre?: WavetableGenre;
  role?: WavetableRole;
  category?: SynthPresetSummary["category"];
}

export const packageIds = Object.keys(packages) as WavetablePackageId[];
const roleByCategory: Record<SynthPresetSummary["category"], WavetableRole> = {
  pluck: "pluck",
  lead: "lead",
  bass: "bass",
  keys: "key",
  organ: "key",
  mallet: "key",
  percussion: "synth",
  arp: "synth",
  texture: "synth",
  fx: "synth",
  pad: "synth",
  chord: "chord",
  sub: "sub",
  synth: "synth",
};
const specialRoles: Partial<Record<WavetablePresetId, WavetableRole>> = {
  terraceStab: "chord",
  ribbonChop: "chord",
  cloudLifts: "chord",
  subDrop808: "sub",
  reeseSubBass: "bass",
  vintagePwmBrass: "chord",
  cyberArpSeq: "synth",
};
export function describe(
  entry: SynthPresetSummary<WavetablePresetId> & { readonly packageId?: WavetablePackageId },
): WavetableSound {
  const packageId = entry.packageId ?? (entry.genre ? defaults[entry.genre] : "essentials");
  if (packages[packageId].genre !== entry.genre) throw new Error("Inconsistent genre for " + entry.id);
  return { ...entry, packageId, role: specialRoles[entry.id] ?? roleByCategory[entry.category] };
}
