import {
  ErrorCode,
  OxitoneError,
  type ChannelPreset,
  type InstrumentRef,
  type WavetableOptions,
} from "@oxitone/protocol";
import { parsePreset } from "../presets/preset.js";
import { wavetable } from "./builders.js";
import { WAVETABLE_PRESETS } from "./wavetable-preset-data.js";
import { wavetablePresetEffects } from "./wavetable-preset-fx.js";
import type { SynthPresetSummary, WavetablePresetId } from "./wavetable-preset-types.js";

export type { SynthPresetSummary, WavetablePresetId } from "./wavetable-preset-types.js";

export const WAVETABLE_PRESET_IDS = Object.keys(WAVETABLE_PRESETS) as readonly WavetablePresetId[];

function requirePresetEntry(id: WavetablePresetId) {
  if (!Object.hasOwn(WAVETABLE_PRESETS, id)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `Unknown wavetable preset "${String(id)}"`);
  }
  return WAVETABLE_PRESETS[id];
}

function mergeOverrides(base: WavetableOptions, overrides: WavetableOptions): WavetableOptions {
  const merged = { ...base, ...overrides };
  for (const key of [
    "oscA",
    "oscB",
    "filter",
    "filterEnvelope",
    "amp",
    "sub",
    "noise",
    "lfo",
    "lfo2",
    "modEnvelope",
  ] as const) {
    if (base[key] || overrides[key]) {
      Object.assign(merged, { [key]: { ...base[key], ...overrides[key] } });
    }
  }
  return merged;
}

/** List all built-in Serum-style wavetable presets with metadata. */
export function listWavetablePresets(): readonly SynthPresetSummary<WavetablePresetId>[] {
  return WAVETABLE_PRESET_IDS.map((id) => WAVETABLE_PRESETS[id].summary);
}

/** Build a Serum-style wavetable `InstrumentRef` from a curated preset ID. */
export function wavetablePreset(id: WavetablePresetId, overrides: WavetableOptions = {}): InstrumentRef {
  return wavetable(mergeOverrides(requirePresetEntry(id).options, overrides));
}

/** Build a validated `ChannelPreset` combining the wavetable preset instrument and its FX chain. */
export function createWavetableChannelPreset(id: WavetablePresetId): ChannelPreset {
  const entry = requirePresetEntry(id);
  return parsePreset({
    kind: "channel",
    formatVersion: "1.0",
    abiMajor: 1,
    name: entry.summary.name,
    instrument: wavetable(entry.options),
    effectChain: wavetablePresetEffects(id),
    level: entry.level ?? 0.9,
    pan: 0,
    swing: 0,
    samples: [],
  }) as ChannelPreset;
}
