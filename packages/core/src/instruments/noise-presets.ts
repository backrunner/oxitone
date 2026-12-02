import { ErrorCode, OxitoneError, type ChannelPreset, type InstrumentRef, type NoiseOptions } from "@oxitone/protocol";
import { parsePreset } from "../presets/preset.js";
import { noise } from "./noise.js";
import { NOISE_PRESETS, noisePresetEffects, type NoisePresetId } from "./noise-preset-data.js";
import type { SynthPresetSummary } from "./wavetable-preset-types.js";

export type { NoisePresetId } from "./noise-preset-data.js";

export const NOISE_PRESET_IDS = Object.keys(NOISE_PRESETS) as readonly NoisePresetId[];

function requirePresetEntry(id: NoisePresetId) {
  if (!Object.hasOwn(NOISE_PRESETS, id)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `Unknown noise preset "${String(id)}"`);
  }
  return NOISE_PRESETS[id];
}

function mergeOverrides(base: NoiseOptions, overrides: NoiseOptions): NoiseOptions {
  const merged = { ...base, ...overrides };
  for (const key of ["filter", "filterEnvelope", "lfo", "amp"] as const) {
    if (base[key] || overrides[key]) {
      Object.assign(merged, { [key]: { ...base[key], ...overrides[key] } });
    }
  }
  return merged;
}

/** List all built-in noise generator presets with metadata. */
export function listNoisePresets(): readonly SynthPresetSummary<NoisePresetId>[] {
  return NOISE_PRESET_IDS.map((id) => NOISE_PRESETS[id].summary);
}

/** Build a native `oxitone.noise@1.0.0` `InstrumentRef` from a curated preset ID. */
export function noisePreset(id: NoisePresetId, overrides: NoiseOptions = {}): InstrumentRef {
  return noise(mergeOverrides(requirePresetEntry(id).options, overrides));
}

/** Return the curated built-in insert effect chain paired with a noise preset. */
export { noisePresetEffects };

/** Build a validated `ChannelPreset` combining a noise preset and its FX chain. */
export function createNoiseChannelPreset(id: NoisePresetId): ChannelPreset {
  const entry = requirePresetEntry(id);
  return parsePreset({
    kind: "channel",
    formatVersion: "1.0",
    abiMajor: 1,
    name: entry.summary.name,
    instrument: noise(entry.options),
    effectChain: noisePresetEffects(id),
    level: entry.level ?? 0.85,
    pan: 0,
    swing: 0,
    samples: [],
  }) as ChannelPreset;
}
