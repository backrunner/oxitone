import {
  additiveOptionsSchema,
  ErrorCode,
  OxitoneError,
  type AdditiveOptions,
  type ChannelPreset,
  type InstrumentRef,
} from "@oxitone/protocol";
import { parseAuthoring } from "../../authoring-validation.js";
import { parsePreset } from "../../presets/preset.js";
import { additive } from "./instrument.js";
import { ADDITIVE_PRESETS } from "./catalog.js";
import { additivePresetEffects, type AdditivePresetId } from "./effects.js";
import type { SynthPresetSummary } from "../preset-summary.js";

export type { AdditivePresetId } from "./effects.js";

export const ADDITIVE_PRESET_IDS = Object.keys(ADDITIVE_PRESETS) as readonly AdditivePresetId[];

function requirePresetEntry(id: AdditivePresetId) {
  if (!Object.hasOwn(ADDITIVE_PRESETS, id)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `Unknown additive preset "${String(id)}"`);
  }
  return ADDITIVE_PRESETS[id];
}

function mergeOverrides(base: AdditiveOptions, input: AdditiveOptions): AdditiveOptions {
  const overrides = parseAuthoring(additiveOptionsSchema, input, "additive");
  const merged = { ...base, ...overrides };
  for (const key of ["formant", "modEnvelope", "lfo", "amp"] as const) {
    if (base[key] || overrides[key]) {
      Object.assign(merged, { [key]: { ...base[key], ...overrides[key] } });
    }
  }
  return merged;
}

/** List all built-in additive synthesizer presets with metadata. */
export function listAdditivePresets(): readonly SynthPresetSummary<AdditivePresetId>[] {
  return ADDITIVE_PRESET_IDS.map((id) => ADDITIVE_PRESETS[id].summary);
}

/** Build a native `oxitone.additive@1.0.0` `InstrumentRef` from a curated preset ID. */
export function additivePreset(id: AdditivePresetId, overrides: AdditiveOptions = {}): InstrumentRef {
  return additive(mergeOverrides(requirePresetEntry(id).options, overrides));
}

/** Return the curated built-in insert effect chain paired with an additive preset. */
export { additivePresetEffects };

/** Build a validated `ChannelPreset` combining an additive preset and its FX chain. */
export function createAdditiveChannelPreset(id: AdditivePresetId, overrides: AdditiveOptions = {}): ChannelPreset {
  const entry = requirePresetEntry(id);
  return parsePreset({
    kind: "channel",
    formatVersion: "1.0",
    abiMajor: 1,
    name: entry.summary.name,
    instrument: additivePreset(id, overrides),
    effectChain: additivePresetEffects(id),
    level: entry.level ?? 0.9,
    pan: 0,
    swing: 0,
    samples: [],
  }) as ChannelPreset;
}
