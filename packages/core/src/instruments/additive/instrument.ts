import { additiveOptionsSchema, type AdditiveOptions, type InstrumentRef } from "@oxitone/protocol";
import { parseAuthoring } from "../../authoring-validation.js";
import { copyNumbers, instrumentRef, LFO_SHAPES, VOICE_MODES } from "../parameters.js";

export type { AdditiveOptions } from "@oxitone/protocol";

/** Built-in AdditiveSynth (`oxitone.additive@1.0.0`). Omitted options retain native defaults. */
export function additive(options: AdditiveOptions = {}): InstrumentRef {
  const value = parseAuthoring(additiveOptionsSchema, options, "additive");
  const parameters: Record<string, number> = {};

  for (const key of [
    "partials",
    "rolloff",
    "evenOdd",
    "fundamental",
    "stretch",
    "phaseSpread",
    "comb",
    "harmonicDecay",
    "shimmer",
    "spread",
    "glide",
    "velocitySensitivity",
    "level",
    "pan",
  ] as const) {
    if (value[key] !== undefined) parameters[key] = value[key];
  }

  copyNumbers(parameters, "formant", value.formant);
  copyNumbers(parameters, "modEnv", value.modEnvelope);
  copyNumbers(parameters, "lfo", value.lfo);
  copyNumbers(parameters, "amp", value.amp);

  if (value.lfo?.shape !== undefined) {
    parameters["lfo.shape"] = LFO_SHAPES.indexOf(value.lfo.shape);
  }
  if (value.voiceMode !== undefined) {
    parameters.voiceMode = VOICE_MODES.indexOf(value.voiceMode);
  }

  return instrumentRef("additive", parameters);
}
