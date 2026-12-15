import type { EffectRef } from "@oxitone/protocol";
import { effect } from "../../channels/effects.js";

export type AdditivePresetId =
  | "jazzDrawbarOrgan"
  | "cathedralPipeOrgan"
  | "angelicChoirPad"
  | "tubularChurchBell"
  | "crystalGlassHarmonica"
  | "woodenHollowMarimba"
  | "tineElectricPiano"
  | "spectralReedLead"
  | "shimmerHarmonicPad"
  | "pluckedHarpsichord"
  | "harmonicSubBass"
  | "metallicGongDrone";

/** Curated built-in insert effect chain tailored to each additive synth preset. */
export function additivePresetEffects(id: AdditivePresetId): EffectRef[] {
  switch (id) {
    case "jazzDrawbarOrgan":
      return [
        effect("chorus", { rateHz: 5.5, depth: 0.45, delayMs: 8, width: 1.4 }, { mix: 0.35 }),
        effect("tape", { driveDb: 3.5, wow: 0.04, flutter: 0.03, toneHz: 8000, outputDb: -0.5 }),
        effect("reverb", { decaySeconds: 1.6, damping: 0.55, predelayMs: 14, highpassHz: 180 }, { mix: 0.16 }),
      ];
    case "cathedralPipeOrgan":
      return [
        effect("eq", { "band1.freqHz": 60, "band1.gainDb": 1, "band4.freqHz": 9000, "band4.gainDb": -1 }),
        effect(
          "reverb",
          { decaySeconds: 4.5, damping: 0.48, predelayMs: 36, highpassHz: 140, width: 1.3 },
          { mix: 0.32 },
        ),
      ];
    case "angelicChoirPad":
    case "shimmerHarmonicPad":
      return [
        effect("chorus", { rateHz: 0.45, depth: 0.42, delayMs: 15, width: 1.35 }, { mix: 0.28 }),
        effect(
          "reverb",
          { decaySeconds: 3.6, damping: 0.45, predelayMs: 30, highpassHz: 190, width: 1.25 },
          { mix: 0.3 },
        ),
      ];
    case "tubularChurchBell":
    case "metallicGongDrone":
      return [
        effect("eq", { "band1.freqHz": 110, "band1.gainDb": -2, "band4.freqHz": 9500, "band4.gainDb": 1.5 }),
        effect(
          "reverb",
          { decaySeconds: 3.8, damping: 0.4, predelayMs: 28, highpassHz: 160, width: 1.3 },
          { mix: 0.28 },
        ),
      ];
    case "crystalGlassHarmonica":
      return [
        effect("delay", { timeBeats: 0.5, feedback: 0.35, feedbackFilterHz: 6000, pingPong: 1 }, { mix: 0.2 }),
        effect("reverb", { decaySeconds: 2.9, damping: 0.35, predelayMs: 24, highpassHz: 240 }, { mix: 0.26 }),
      ];
    case "woodenHollowMarimba":
      return [
        effect("eq", { "band2.freqHz": 420, "band2.q": 1.1, "band2.gainDb": 1.5 }),
        effect("reverb", { decaySeconds: 1.4, damping: 0.6, predelayMs: 12, highpassHz: 200 }, { mix: 0.16 }),
      ];
    case "tineElectricPiano":
      return [
        effect("chorus", { rateHz: 0.65, depth: 0.4, delayMs: 12, feedback: 0.1, width: 1.25 }, { mix: 0.3 }),
        effect("tape", { driveDb: 2.0, wow: 0.05, flutter: 0.03, toneHz: 8500, outputDb: -0.5 }),
        effect("reverb", { decaySeconds: 1.8, damping: 0.5, predelayMs: 16, highpassHz: 180 }, { mix: 0.16 }),
      ];
    case "spectralReedLead":
      return [
        effect("saturator", { curve: 0, oversample: 1, driveDb: 3, outputDb: -0.5 }),
        effect("delay", { timeBeats: 0.375, feedback: 0.32, feedbackFilterHz: 4200, pingPong: 1 }, { mix: 0.2 }),
        effect("reverb", { decaySeconds: 1.8, damping: 0.5, predelayMs: 18, highpassHz: 220 }, { mix: 0.16 }),
      ];
    case "pluckedHarpsichord":
      return [
        effect("eq", { "band1.freqHz": 120, "band1.gainDb": -2.5, "band4.freqHz": 7000, "band4.gainDb": 1.5 }),
        effect("reverb", { decaySeconds: 1.7, damping: 0.55, predelayMs: 14, highpassHz: 220 }, { mix: 0.18 }),
      ];
    case "harmonicSubBass":
      return [
        effect("compressor", { thresholdDb: -16, ratio: 3, attackMs: 8, releaseMs: 120, makeupDb: 1 }),
        effect("limiter", { ceilingDb: -0.8, releaseMs: 60, inputDb: 0 }),
      ];
  }
}
