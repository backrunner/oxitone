import type { InstrumentRef } from "@oxitone/protocol";

// Indices follow the native parameter descriptors.
export const LFO_SHAPES = ["sine", "triangle", "ramp", "square"] as const;
export const VOICE_MODES = ["poly", "mono", "legato"] as const;
export const FILTER_TYPES = ["lowpass", "highpass", "bandpass", "off"] as const;

export function instrumentRef(
  name: "additive" | "noise" | "sampler" | "slicer" | "wavetable",
  parameters: Record<string, number>,
): InstrumentRef {
  return { pluginId: `oxitone.${name}`, pluginVersion: "1.0.0", parameters };
}

export function copyNumbers(parameters: Record<string, number>, prefix: string, input: object | undefined): void {
  if (!input) return;
  for (const [key, value] of Object.entries(input)) {
    if (typeof value === "number") parameters[`${prefix}.${key}`] = value;
  }
}
