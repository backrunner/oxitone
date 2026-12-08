import { effect, type EffectRef } from "@oxitone/core";
import type { SynthSoundpackId, WorldSoundpackId } from "./types.js";

export type ModernAndWorldEffectId =
  | "overdrive-guitar"
  | "distortion-guitar"
  | "steel-guitar"
  | "lately-bass"
  | "jazz-bass"
  | "growl-bass"
  | "electric-upright-bass"
  | "soprano-saxophone"
  | "alto-saxophone"
  | "baritone-saxophone"
  | "clavinet"
  | "celesta"
  | WorldSoundpackId
  | SynthSoundpackId;

/** Return curated built-in insert effect chains for modern band, world, and vintage synth soundpacks. */
export function buildModernAndWorldEffects(id: ModernAndWorldEffectId): EffectRef[] {
  switch (id) {
    case "overdrive-guitar":
      return [
        effect("eq", {
          "band1.freqHz": 90,
          "band1.gainDb": -2.5,
          "band3.freqHz": 1800,
          "band3.q": 0.9,
          "band3.gainDb": 1.5,
          "band4.freqHz": 6500,
          "band4.gainDb": -1.5,
        }),
        effect("compressor", { thresholdDb: -13, ratio: 2.2, attackMs: 12, releaseMs: 130, kneeDb: 6, makeupDb: 3.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.25, damping: 0.56, predelayMs: 14, highpassHz: 220, lowpassHz: 6000, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
    case "distortion-guitar":
      return [
        effect("eq", {
          "band1.freqHz": 100,
          "band1.gainDb": -3.0,
          "band2.freqHz": 420,
          "band2.q": 1.1,
          "band2.gainDb": -1.5,
          "band3.freqHz": 2600,
          "band3.q": 0.9,
          "band3.gainDb": 1.8,
          "band4.freqHz": 7000,
          "band4.gainDb": -2.2,
        }),
        effect("compressor", { thresholdDb: -12, ratio: 2.5, attackMs: 10, releaseMs: 110, kneeDb: 5, makeupDb: 3.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.0, damping: 0.62, predelayMs: 12, highpassHz: 250, lowpassHz: 5200, width: 1.0 },
          { mix: 0.11 },
        ),
      ];
    case "steel-guitar":
      return [
        effect("eq", {
          "band1.freqHz": 90,
          "band1.gainDb": -2.0,
          "band2.freqHz": 220,
          "band2.q": 1.1,
          "band2.gainDb": -1.5,
          "band4.freqHz": 6800,
          "band4.gainDb": 1.6,
        }),
        effect("compressor", { thresholdDb: -18, ratio: 2.2, attackMs: 18, releaseMs: 140, kneeDb: 6, makeupDb: 2.0 }),
        effect(
          "reverb",
          { decaySeconds: 1.85, damping: 0.5, predelayMs: 16, highpassHz: 190, lowpassHz: 8800, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "lately-bass":
      return [
        effect("eq", {
          "band1.freqHz": 55,
          "band1.gainDb": 1.5,
          "band2.freqHz": 140,
          "band2.q": 1.0,
          "band2.gainDb": 1.2,
          "band3.freqHz": 1600,
          "band3.q": 0.9,
          "band3.gainDb": 1.0,
        }),
        effect("saturator", { driveDb: 1.8, outputDb: -0.6, curve: 0 }),
        effect("compressor", { thresholdDb: -14, ratio: 2.8, attackMs: 8, releaseMs: 90, kneeDb: 5, makeupDb: 3.5 }),
      ];
    case "jazz-bass":
      return [
        effect("eq", {
          "band1.freqHz": 50,
          "band1.gainDb": 1.5,
          "band2.freqHz": 120,
          "band2.q": 0.9,
          "band2.gainDb": 1.0,
          "band3.freqHz": 950,
          "band3.q": 0.9,
          "band3.gainDb": 1.2,
        }),
        effect("compressor", { thresholdDb: -18, ratio: 3.0, attackMs: 12, releaseMs: 120, kneeDb: 6, makeupDb: 2.2 }),
      ];
    case "growl-bass":
      return [
        effect("eq", {
          "band1.freqHz": 55,
          "band1.gainDb": 1.2,
          "band3.freqHz": 1100,
          "band3.q": 0.9,
          "band3.gainDb": 2.0,
          "band4.freqHz": 3200,
          "band4.gainDb": 1.2,
        }),
        effect("saturator", { driveDb: 2.8, outputDb: -0.9, curve: 0 }),
        effect("compressor", { thresholdDb: -16, ratio: 3.5, attackMs: 10, releaseMs: 110, kneeDb: 5, makeupDb: 1.8 }),
      ];
    case "electric-upright-bass":
      return [
        effect("eq", {
          "band1.freqHz": 48,
          "band1.gainDb": 1.0,
          "band2.freqHz": 220,
          "band2.q": 0.9,
          "band2.gainDb": 1.2,
          "band4.freqHz": 5500,
          "band4.gainDb": -1.8,
        }),
        effect("compressor", { thresholdDb: -16, ratio: 2.5, attackMs: 14, releaseMs: 140, kneeDb: 6, makeupDb: 1.2 }),
        effect(
          "reverb",
          { decaySeconds: 1.1, damping: 0.6, predelayMs: 14, highpassHz: 180, lowpassHz: 4800, width: 1.0 },
          { mix: 0.1 },
        ),
      ];
    case "soprano-saxophone":
    case "alto-saxophone":
    case "baritone-saxophone":
      return [
        effect("eq", {
          "band1.freqHz": id === "baritone-saxophone" ? 65 : 110,
          "band1.gainDb": id === "baritone-saxophone" ? -1.5 : -2.0,
          "band3.freqHz": 2800,
          "band3.q": 0.85,
          "band3.gainDb": 0.8,
          "band4.freqHz": 8500,
          "band4.gainDb": -1.0,
        }),
        effect("compressor", { thresholdDb: -16, ratio: 2.2, attackMs: 16, releaseMs: 140, kneeDb: 6, makeupDb: 2.6 }),
        effect(
          "reverb",
          { decaySeconds: 2.0, damping: 0.54, predelayMs: 20, highpassHz: 190, lowpassHz: 7500, width: 1.0 },
          { mix: 0.18 },
        ),
      ];
    case "handpan":
    case "wine-glasses":
      return [
        effect("eq", { "band1.freqHz": 85, "band1.gainDb": -1.8, "band4.freqHz": 6500, "band4.gainDb": 1.2 }),
        effect(
          "reverb",
          { decaySeconds: 2.9, damping: 0.42, predelayMs: 22, highpassHz: 180, lowpassHz: 9500, width: 1.0 },
          { mix: 0.25 },
        ),
      ];
    case "accordion":
      return [
        effect("eq", {
          "band1.freqHz": 95,
          "band1.gainDb": -2.0,
          "band2.freqHz": 600,
          "band2.q": 0.8,
          "band2.gainDb": 0.8,
          "band4.freqHz": 5500,
          "band4.gainDb": -1.5,
        }),
        effect("tape", { driveDb: 1.8, wow: 0.03, flutter: 0.02, toneHz: 7000, outputDb: -0.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.5, damping: 0.56, predelayMs: 14, highpassHz: 200, lowpassHz: 6500, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "dan-tranh":
    case "balafon":
      return [
        ...(id === "balafon"
          ? [effect("stereoImager", { lowHz: 220, highHz: 2400, lowWidth: 0.45, midWidth: 0.92, highWidth: 1.0 })]
          : []),
        effect("eq", {
          "band1.freqHz": 90,
          "band1.gainDb": -2.0,
          "band3.freqHz": 3200,
          "band3.q": 0.85,
          "band3.gainDb": 1.0,
        }),
        effect(
          "reverb",
          { decaySeconds: 1.9, damping: 0.5, predelayMs: 16, highpassHz: 190, lowpassHz: 8500, width: 1.0 },
          { mix: 0.18 },
        ),
      ];
    case "harmonica":
      return [
        effect("eq", {
          "band1.freqHz": 140,
          "band1.gainDb": -2.2,
          "band2.freqHz": 900,
          "band2.q": 0.85,
          "band2.gainDb": 1.0,
          "band4.freqHz": 6000,
          "band4.gainDb": -1.8,
        }),
        effect("tape", { driveDb: 2.2, wow: 0.02, flutter: 0.02, toneHz: 6200, outputDb: -0.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.7, damping: 0.56, predelayMs: 16, highpassHz: 220, lowpassHz: 6400, width: 1.0 },
          { mix: 0.17 },
        ),
      ];
    case "analog-brass":
      return [
        effect("eq", {
          "band1.freqHz": 70,
          "band1.gainDb": -1.5,
          "band2.freqHz": 320,
          "band2.q": 0.85,
          "band2.gainDb": 1.0,
          "band4.freqHz": 6500,
          "band4.gainDb": 1.0,
        }),
        effect("chorus", { rateHz: 0.45, depth: 0.42, delayMs: 11, feedback: 0.1, width: 1.0 }, { mix: 0.26 }),
        effect(
          "reverb",
          { decaySeconds: 2.2, damping: 0.48, predelayMs: 20, highpassHz: 180, lowpassHz: 8800, width: 1.0 },
          { mix: 0.2 },
        ),
      ];
    case "string-machine":
      return [
        effect("chorus", { rateHz: 0.55, depth: 0.55, delayMs: 13, feedback: 0.15, width: 1.0 }, { mix: 0.38 }),
        effect("eq", { "band1.freqHz": 95, "band1.gainDb": -2.0, "band4.freqHz": 7500, "band4.gainDb": 1.2 }),
        effect(
          "reverb",
          { decaySeconds: 2.8, damping: 0.46, predelayMs: 24, highpassHz: 180, lowpassHz: 9000, width: 1.0 },
          { mix: 0.24 },
        ),
      ];
    case "synth-choir":
    case "sweep-pad":
      return [
        effect("chorus", { rateHz: 0.35, depth: 0.38, delayMs: 14, feedback: 0.12, width: 1.0 }, { mix: 0.25 }),
        effect("eq", { "band1.freqHz": 85, "band1.gainDb": -2.0, "band4.freqHz": 8000, "band4.gainDb": 1.0 }),
        effect(
          "reverb",
          { decaySeconds: 3.4, damping: 0.45, predelayMs: 28, highpassHz: 160, lowpassHz: 9200, width: 1.0 },
          { mix: 0.28 },
        ),
      ];
    case "clavinet":
      return [
        effect("eq", {
          "band1.freqHz": 95,
          "band1.gainDb": -2.2,
          "band3.freqHz": 1400,
          "band3.q": 1.0,
          "band3.gainDb": 2.2,
          "band4.freqHz": 4200,
          "band4.gainDb": 1.5,
        }),
        effect("saturator", { driveDb: 2.0, outputDb: -0.6, curve: 0 }),
        effect("compressor", { thresholdDb: -16, ratio: 3.0, attackMs: 6, releaseMs: 90, kneeDb: 5, makeupDb: 1.6 }),
        effect(
          "reverb",
          { decaySeconds: 0.95, damping: 0.58, predelayMs: 10, highpassHz: 240, lowpassHz: 6200, width: 1.0 },
          { mix: 0.1 },
        ),
      ];
    case "celesta":
      return [
        effect("eq", { "band1.freqHz": 120, "band1.gainDb": -2.0, "band4.freqHz": 7200, "band4.gainDb": 1.2 }),
        effect(
          "reverb",
          { decaySeconds: 2.6, damping: 0.45, predelayMs: 22, highpassHz: 200, lowpassHz: 9600, width: 1.0 },
          { mix: 0.24 },
        ),
      ];
  }
}
