import type { EffectRef } from "@oxitone/protocol";
import { effect } from "../../channels/effects.js";
import type { NoisePresetId } from "./catalog.js";

/** Curated built-in insert effect chain tailored to each noise preset. */
export function noisePresetEffects(id: NoisePresetId): EffectRef[] {
  switch (id) {
    case "pureWhiteNoise":
    case "monoWhiteUtility":
      return [];
    case "openAir":
    case "distantWind":
      return [effect("reverb", { decaySeconds: 4.6, damping: 0.48, predelayMs: 31, highpassHz: 180 }, { mix: 0.29 })];
    case "shoreBreak":
    case "nightRain":
      return [effect("reverb", { decaySeconds: 1.9, damping: 0.62, predelayMs: 12, highpassHz: 160 }, { mix: 0.18 })];
    case "reverseBreath":
      return [effect("reverb", { decaySeconds: 1.2, damping: 0.38, predelayMs: 16, highpassHz: 320 }, { mix: 0.13 })];
    case "jetPass":
      return [
        effect("delay", { timeBeats: 0.375, feedback: 0.24, feedbackFilterHz: 4200, pingPong: 1 }, { mix: 0.17 }),
        effect("reverb", { decaySeconds: 2.1, damping: 0.52, predelayMs: 22, highpassHz: 195 }, { mix: 0.21 }),
      ];
    case "edmWhiteRiser":
      return [
        effect("chorus", { rateHz: 0.5, depth: 0.4, delayMs: 14, width: 1.3 }, { mix: 0.22 }),
        effect("delay", { timeBeats: 0.375, feedback: 0.38, feedbackFilterHz: 4800, pingPong: 1 }, { mix: 0.22 }),
        effect("reverb", { decaySeconds: 3.2, damping: 0.45, predelayMs: 24, highpassHz: 220 }, { mix: 0.28 }),
      ];
    case "whiteImpactFall":
      return [
        effect("eq", { "band1.freqHz": 120, "band1.gainDb": -3, "band4.freqHz": 9000, "band4.gainDb": -1 }),
        effect("reverb", { decaySeconds: 4.0, damping: 0.5, predelayMs: 28, highpassHz: 180 }, { mix: 0.32 }),
      ];
    case "snareWireSnap":
      return [
        effect("transientShaper", { attackDb: 3.5, sustainDb: -3 }),
        effect("reverb", { decaySeconds: 0.9, damping: 0.55, predelayMs: 8, highpassHz: 350 }, { mix: 0.16 }),
      ];
    case "airyHatSizzle":
      return [
        effect("eq", { "band1.freqHz": 320, "band1.gainDb": -4, "band4.freqHz": 11000, "band4.gainDb": 1.5 }),
        effect("reverb", { decaySeconds: 0.75, damping: 0.5, predelayMs: 6, highpassHz: 500 }, { mix: 0.12 }),
      ];
    case "warmPinkTapeBed":
      return [
        effect("tape", { driveDb: 2.5, wow: 0.08, flutter: 0.05, toneHz: 6200, outputDb: -0.5 }),
        effect("reverb", { decaySeconds: 2.4, damping: 0.6, predelayMs: 18, highpassHz: 180 }, { mix: 0.2 }),
      ];
    case "vinylDustCrackle":
      return [
        effect("tape", { driveDb: 2.0, wow: 0.06, flutter: 0.04, toneHz: 5200, outputDb: -0.5 }),
        effect("eq", { "band1.freqHz": 260, "band1.gainDb": -3, "band4.freqHz": 8500, "band4.gainDb": -1.5 }),
      ];
  }
}
