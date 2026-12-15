import { ErrorCode, OxitoneError, type EffectRef } from "@oxitone/protocol";
import { WAVETABLE_PRESETS } from "./catalog.js";
import { effect } from "../../channels/effects.js";
import type { WavetablePresetId } from "./preset-types.js";

/** Curated insert effects tailored to each wavetable preset. */
export function wavetablePresetEffects(id: WavetablePresetId): EffectRef[] {
  switch (id) {
    case "hypersawAnthem":
      return [
        effect("eq", { "band1.freqHz": 110, "band1.gainDb": -3.5, "band4.freqHz": 8500, "band4.gainDb": 1.5 }),
        effect("multibandDynamics", { depth: 0.45, upwardDb: 6, downwardRatio: 3, highGainDb: 1.5 }),
        effect(
          "reverb",
          { decaySeconds: 2.2, damping: 0.45, predelayMs: 24, highpassHz: 250, lowpassHz: 9500, ducking: 0.35 },
          { mix: 0.2 },
        ),
      ];
    case "serumPluck":
      return [
        effect("chorus", { rateHz: 0.8, depth: 0.35, delayMs: 12, width: 1.2 }, { mix: 0.25 }),
        effect(
          "delay",
          { timeBeats: 0.375, feedback: 0.38, feedbackFilterHz: 4200, pingPong: 1, highpassHz: 220, ducking: 0.35 },
          { mix: 0.24 },
        ),
        effect("reverb", { decaySeconds: 1.9, damping: 0.5, predelayMs: 16, highpassHz: 220 }, { mix: 0.18 }),
      ];
    case "neuroGrowlBass":
      return [
        effect("distortion", { mode: 2, driveDb: 7.5, toneHz: 6800, outputDb: -2 }),
        effect("multibandDynamics", { depth: 0.65, upwardDb: 9, downwardRatio: 4.5, lowGainDb: 2, highGainDb: 2.5 }),
        effect("spreader", { width: 1.35, amount: 0.55, bassMonoHz: 140 }),
      ];
    case "reeseSubBass":
      return [
        effect("saturator", { curve: 0, oversample: 1, driveDb: 6, outputDb: -2 }),
        effect("spreader", { width: 1.4, amount: 0.65, bassMonoHz: 125 }),
        effect("limiter", { ceilingDb: -1, releaseMs: 60, inputDb: 0 }),
      ];
    case "acidSquelch303":
      return [
        effect("distortion", { mode: 0, driveDb: 11, toneHz: 5200, outputDb: -3 }),
        effect("delay", { timeBeats: 0.375, feedback: 0.35, feedbackFilterHz: 2800, pingPong: 1 }, { mix: 0.2 }),
      ];
    case "hardSyncLead":
      return [
        effect("saturator", { curve: 1, oversample: 1, driveDb: 4, outputDb: -1 }),
        effect(
          "delay",
          { timeBeats: 0.5, feedback: 0.32, feedbackFilterHz: 4600, pingPong: 1, ducking: 0.4 },
          { mix: 0.22 },
        ),
        effect("reverb", { decaySeconds: 1.8, damping: 0.5, predelayMs: 18, highpassHz: 240 }, { mix: 0.16 }),
      ];
    case "metallicFmBass":
      return [
        effect("distortion", { mode: 1, driveDb: 5, toneHz: 7500, outputDb: -1.5 }),
        effect("compressor", { thresholdDb: -14, ratio: 3.5, attackMs: 4, releaseMs: 90, makeupDb: 1.5 }),
        effect("spreader", { width: 1.25, amount: 0.45, bassMonoHz: 130 }),
      ];
    case "vocalFormantPad":
    case "evolvingHaloPad":
      return [
        effect("chorus", { rateHz: 0.45, depth: 0.5, delayMs: 16, feedback: 0.15, width: 1.4 }, { mix: 0.32 }),
        effect("eq", { "band1.freqHz": 120, "band1.gainDb": -3 }),
        effect(
          "reverb",
          { decaySeconds: 3.8, damping: 0.42, predelayMs: 32, highpassHz: 200, width: 1.3 },
          { mix: 0.3 },
        ),
      ];
    case "crystalGlassBell":
      return [
        effect("eq", { "band1.freqHz": 180, "band1.gainDb": -4, "band4.freqHz": 9000, "band4.gainDb": 2 }),
        effect("delay", { timeBeats: 0.75, feedback: 0.35, feedbackFilterHz: 6200, pingPong: 1 }, { mix: 0.2 }),
        effect("reverb", { decaySeconds: 2.8, damping: 0.35, predelayMs: 22, highpassHz: 260 }, { mix: 0.26 }),
      ];
    case "westCoastFold":
      return [
        effect("tape", { driveDb: 3.5, wow: 0.04, flutter: 0.03, toneHz: 9000, outputDb: -0.5 }),
        effect("delay", { timeBeats: 0.375, feedback: 0.28, feedbackFilterHz: 3800, pingPong: 1 }, { mix: 0.18 }),
      ];
    case "vintagePwmBrass":
      return [
        effect("chorus", { rateHz: 0.55, depth: 0.45, delayMs: 14, feedback: 0.1, width: 1.3 }, { mix: 0.35 }),
        effect("tape", { driveDb: 2.5, wow: 0.08, flutter: 0.04, toneHz: 7500, outputDb: -0.5 }),
        effect("reverb", { decaySeconds: 1.7, damping: 0.55, predelayMs: 18, highpassHz: 180 }, { mix: 0.18 }),
      ];
    case "cyberArpSeq":
      return [
        effect(
          "delay",
          { timeBeats: 0.375, feedback: 0.42, feedbackFilterHz: 5000, pingPong: 1, ducking: 0.25 },
          { mix: 0.26 },
        ),
        effect("compressor", { thresholdDb: -16, ratio: 3, attackMs: 8, releaseMs: 120, makeupDb: 1.5 }),
      ];
    case "dreamyKeys":
      return [
        effect("chorus", { rateHz: 0.6, depth: 0.4, delayMs: 15, feedback: 0.12, width: 1.25 }, { mix: 0.28 }),
        effect("reverb", { decaySeconds: 2.3, damping: 0.58, predelayMs: 20, highpassHz: 190 }, { mix: 0.22 }),
      ];
    case "subDrop808":
      return [
        effect("saturator", { curve: 0, oversample: 1, driveDb: 4.5, outputDb: -1 }),
        effect("limiter", { ceilingDb: -0.8, releaseMs: 50, inputDb: 0 }),
      ];
    case "hooverRaveLead":
      return [
        effect("chorus", { rateHz: 1.2, depth: 0.65, delayMs: 18, feedback: 0.25, width: 1.6 }, { mix: 0.4 }),
        effect("reverb", { decaySeconds: 1.6, damping: 0.5, predelayMs: 15, highpassHz: 240 }, { mix: 0.2 }),
      ];
    default: {
      const build = Object.hasOwn(WAVETABLE_PRESETS, id) && WAVETABLE_PRESETS[id].effects;
      if (!build) throw new OxitoneError(ErrorCode.InvalidProject, `Unknown wavetable preset "${String(id)}"`);
      return build();
    }
  }
}
