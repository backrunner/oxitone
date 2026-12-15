import {
  ErrorCode,
  OxitoneError,
  wavetableOptionsSchema,
  type ChannelPreset,
  type InstrumentRef,
  type WavetableOptions,
} from "@oxitone/protocol";
import { parseAuthoring } from "../../authoring-validation.js";
import { parsePreset } from "../../presets/preset.js";
import { wavetable } from "./instrument.js";
import { WAVETABLE_PRESETS } from "./catalog.js";
import { wavetablePresetEffects } from "./effects.js";
import type { WavetablePresetId } from "./preset-types.js";
import {
  describe,
  packageIds,
  packages,
  WAVETABLE_ROLES,
  type WavetableSound,
  type WavetablePackageId,
  type WavetablePresetPackage,
  type WavetablePresetFilter,
} from "./packages.js";

export const WAVETABLE_PRESET_IDS = Object.freeze(Object.keys(WAVETABLE_PRESETS) as WavetablePresetId[]);
const catalog = WAVETABLE_PRESET_IDS.map((id) => describe(WAVETABLE_PRESETS[id].summary));

function requirePresetEntry(id: WavetablePresetId) {
  if (!Object.hasOwn(WAVETABLE_PRESETS, id)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `Unknown wavetable preset "${String(id)}"`);
  }
  return WAVETABLE_PRESETS[id];
}

function mergeOverrides(base: WavetableOptions, input: WavetableOptions): WavetableOptions {
  const overrides = parseAuthoring(wavetableOptionsSchema, input, "wavetable");
  const merged = { ...base, ...overrides };
  for (const key of [
    "oscA",
    "oscB",
    "oscC",
    "filter",
    "filter2",
    "filterEnvelope",
    "amp",
    "sub",
    "noise",
    "lfo",
    "lfo2",
    "lfo3",
    "lfo4",
    "modEnvelope",
    "performance",
  ] as const) {
    if (base[key] || overrides[key]) {
      Object.assign(merged, { [key]: { ...base[key], ...overrides[key] } });
    }
  }
  return merged;
}

/** Browse factory sounds by style and playing role, including the four macro assignments. */
export function listWavetablePresets(filter: WavetablePresetFilter = {}): readonly WavetableSound[] {
  return catalog
    .filter(
      (entry) =>
        (filter.genre === undefined || entry.genre === filter.genre) &&
        (filter.category === undefined || entry.category === filter.category) &&
        (filter.packageId === undefined || entry.packageId === filter.packageId) &&
        (filter.role === undefined || entry.role === filter.role),
    )
    .map((entry) => structuredClone(entry));
}

function manifest(id: WavetablePackageId): WavetablePresetPackage {
  if (!Object.hasOwn(packages, id))
    throw new OxitoneError(ErrorCode.InvalidProject, "Unknown wavetable package " + String(id));
  const entries = catalog.filter((entry) => entry.packageId === id);
  const roles = Object.fromEntries(
    WAVETABLE_ROLES.map((role) => [role, entries.filter((e) => e.role === role).length]),
  ) as WavetablePresetPackage["roles"];
  const { genre, name, description } = packages[id];
  return { id, version: 1, name, description, ...(genre ? { genre } : {}), count: entries.length, roles };
}
export function listWavetablePresetPackages(): readonly WavetablePresetPackage[] {
  return packageIds.map(manifest);
}

/** An independent package selection. Never changes another project or preview. */
export function selectWavetablePresetPackage(packageId: WavetablePackageId) {
  const info = manifest(packageId);
  function member(id: WavetablePresetId) {
    if (describe(requirePresetEntry(id).summary).packageId !== packageId)
      throw new OxitoneError(ErrorCode.InvalidProject, "Preset " + id + " is outside package " + packageId);
    return id;
  }
  return {
    ...info,
    list: (filter: Omit<WavetablePresetFilter, "packageId"> = {}) => listWavetablePresets({ ...filter, packageId }),
    instrument: (id: WavetablePresetId, overrides?: WavetableOptions) => wavetablePreset(member(id), overrides),
    channel: (id: WavetablePresetId, overrides?: WavetableOptions) =>
      createWavetableChannelPreset(member(id), overrides),
  };
}

/** Build a dry wavetable instrument from a factory sound. */
export function wavetablePreset(id: WavetablePresetId, overrides: WavetableOptions = {}): InstrumentRef {
  return wavetable(mergeOverrides(requirePresetEntry(id).options, overrides));
}

/** Build a validated `ChannelPreset` combining the wavetable preset instrument and its FX chain. */
export function createWavetableChannelPreset(id: WavetablePresetId, overrides: WavetableOptions = {}): ChannelPreset {
  const entry = requirePresetEntry(id);
  return parsePreset({
    kind: "channel",
    formatVersion: "1.0",
    abiMajor: 1,
    name: entry.summary.name,
    instrument: wavetablePreset(id, overrides),
    effectChain: wavetablePresetEffects(id),
    level: entry.level ?? 0.9,
    pan: 0,
    swing: 0,
    samples: [],
  }) as ChannelPreset;
}
