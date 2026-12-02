import { noiseColors, noiseOptionsSchema, type InstrumentRef, type NoiseOptions } from "@oxitone/protocol";
import { parseAuthoring } from "../authoring-validation.js";

export type { NoiseColor, NoiseOptions } from "@oxitone/protocol";

const FILTER_TYPES = ["lowpass", "highpass", "bandpass"] as const;
const LFO_SHAPES = ["sine", "triangle", "ramp", "square"] as const;
const VOICE_MODES = ["poly", "mono", "legato"] as const;

function copyNumbers(parameters: Record<string, number>, prefix: string, input: object | undefined): void {
  if (!input) return;
  for (const [key, value] of Object.entries(input)) {
    if (typeof value === "number") {
      parameters[prefix ? `${prefix}.${key}` : key] = value;
    }
  }
}

/** Built-in NoiseGenerator (`oxitone.noise@1.0.0`). Omitted options retain native defaults. */
export function noise(options: NoiseOptions = {}): InstrumentRef {
  const value = parseAuthoring(noiseOptionsSchema, options, "noise");
  const parameters: Record<string, number> = {};

  for (const key of ["density", "width", "seed", "glide", "velocitySensitivity", "level", "pan"] as const) {
    if (value[key] !== undefined) parameters[key] = value[key];
  }

  if (value.color !== undefined) {
    parameters.color = noiseColors.indexOf(value.color);
  }

  copyNumbers(parameters, "filter", value.filter);
  if (value.filter?.type !== undefined) {
    parameters["filter.type"] = FILTER_TYPES.indexOf(value.filter.type);
  }

  copyNumbers(parameters, "filterEnv", value.filterEnvelope);
  copyNumbers(parameters, "lfo", value.lfo);
  if (value.lfo?.shape !== undefined) {
    parameters["lfo.shape"] = LFO_SHAPES.indexOf(value.lfo.shape);
  }

  copyNumbers(parameters, "amp", value.amp);

  if (value.voiceMode !== undefined) {
    parameters.voiceMode = VOICE_MODES.indexOf(value.voiceMode);
  }

  return {
    pluginId: "oxitone.noise",
    pluginVersion: "1.0.0",
    parameters,
  };
}

/** Convenience builder for a white noise generator (`oxitone.noise@1.0.0` with `color: "white"`). */
export function whiteNoise(options: NoiseOptions = {}): InstrumentRef {
  return noise({ ...options, color: options.color ?? "white" });
}
