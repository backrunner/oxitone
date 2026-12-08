import { effect, type EffectRef } from "@oxitone/core";
import type { PianoSoundpackId } from "./types.js";

/** Return curated built-in insert effect chains tailored per piano soundpack. */
export function buildPianoEffects(id: PianoSoundpackId): EffectRef[] {
  switch (id) {
    case "felt-piano":
      return [
        effect("stereoImager", { lowHz: 200, highHz: 2400, lowWidth: 0.4, midWidth: 0.9, highWidth: 1.0 }),
        effect("transientShaper", { attackDb: -4.5, sustainDb: 2, attackMs: 8, releaseMs: 180 }),
        effect("filter", { mode: 0, slope: 0, cutoffHz: 2200, resonance: 0.707 }),
        effect("tape", { driveDb: 2.2, wow: 0.05, flutter: 0.03, toneHz: 4200, outputDb: -1 }),
        effect(
          "reverb",
          { decaySeconds: 2.3, damping: 0.68, predelayMs: 18, highpassHz: 180, lowpassHz: 4800, width: 1.0 },
          { mix: 0.2 },
        ),
      ];
    case "una-corda-soft":
      return [
        effect("stereoImager", { lowHz: 200, highHz: 2400, lowWidth: 0.4, midWidth: 0.9, highWidth: 1.0 }),
        effect("eq", {
          "band1.freqHz": 95,
          "band1.gainDb": -1.5,
          "band2.freqHz": 320,
          "band2.q": 0.9,
          "band2.gainDb": 1.2,
          "band4.freqHz": 4800,
          "band4.gainDb": -2.5,
        }),
        effect(
          "reverb",
          { decaySeconds: 2.1, damping: 0.6, predelayMs: 15, highpassHz: 180, lowpassHz: 6000, width: 1.0 },
          { mix: 0.18 },
        ),
      ];
    case "living-room-upright":
    case "studio-upright":
      return [
        effect("stereoImager", { lowHz: 200, highHz: 2400, lowWidth: 0.4, midWidth: 0.92, highWidth: 1.0 }),
        effect("eq", {
          "band1.freqHz": 85,
          "band1.gainDb": -2,
          "band2.freqHz": 280,
          "band2.q": 1.1,
          "band2.gainDb": -1.5,
          "band4.freqHz": 6500,
          "band4.gainDb": 0.8,
        }),
        effect("compressor", { thresholdDb: -18, ratio: 2, attackMs: 15, releaseMs: 160, kneeDb: 6, makeupDb: 1 }),
        effect(
          "reverb",
          { decaySeconds: 1.4, damping: 0.55, predelayMs: 12, highpassHz: 200, lowpassHz: 6800, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
    case "vintage-upright":
      return [
        effect("tape", { driveDb: 2.6, wow: 0.06, flutter: 0.04, toneHz: 5800, outputDb: -0.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.3, damping: 0.6, predelayMs: 12, highpassHz: 200, lowpassHz: 5800, width: 1.0 },
          { mix: 0.15 },
        ),
      ];
    case "fm-electric-piano":
      return [
        effect("chorus", { rateHz: 0.65, depth: 0.42, delayMs: 12, feedback: 0.1, width: 1.0 }, { mix: 0.28 }),
        effect(
          "reverb",
          { decaySeconds: 1.8, damping: 0.45, predelayMs: 16, highpassHz: 180, lowpassHz: 8500, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "pop-grand":
      return [
        effect("stereoImager", { lowHz: 220, highHz: 2400, lowWidth: 0.45, midWidth: 0.95, highWidth: 1.0 }),
        effect("eq", {
          "band1.freqHz": 75,
          "band1.gainDb": -2.5,
          "band2.freqHz": 290,
          "band2.q": 0.9,
          "band2.gainDb": -2.2,
          "band3.freqHz": 3200,
          "band3.q": 0.75,
          "band3.gainDb": 2.2,
          "band4.freqHz": 8500,
          "band4.gainDb": 2.6,
        }),
        effect("compressor", { thresholdDb: -18, ratio: 3.2, attackMs: 8, releaseMs: 150, kneeDb: 6, makeupDb: 4.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.6, damping: 0.42, predelayMs: 22, highpassHz: 280, lowpassHz: 9500, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
    case "concert-hall-grand":
      return [
        effect("stereoImager", { lowHz: 200, highHz: 2400, lowWidth: 0.45, midWidth: 0.95, highWidth: 1.0 }),
        effect("eq", {
          "band1.freqHz": 60,
          "band1.gainDb": -1.5,
          "band3.freqHz": 2600,
          "band3.q": 0.8,
          "band3.gainDb": 0.8,
          "band4.freqHz": 9000,
          "band4.gainDb": 0.6,
        }),
        effect(
          "reverb",
          { decaySeconds: 2.6, damping: 0.46, predelayMs: 28, highpassHz: 160, lowpassHz: 9200, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
    case "kawai-grand":
      return [
        effect("stereoImager", { lowHz: 200, highHz: 2400, lowWidth: 0.5, midWidth: 0.95, highWidth: 1.0 }),
        effect("eq", {
          "band1.freqHz": 70,
          "band1.gainDb": -2,
          "band2.freqHz": 280,
          "band2.q": 0.9,
          "band2.gainDb": -2,
          "band3.freqHz": 3400,
          "band3.q": 0.75,
          "band3.gainDb": 2.8,
          "band4.freqHz": 8000,
          "band4.gainDb": 3.4,
        }),
        effect("compressor", { thresholdDb: -18, ratio: 2.8, attackMs: 10, releaseMs: 160, kneeDb: 6, makeupDb: 4 }),
        effect(
          "reverb",
          { decaySeconds: 1.8, damping: 0.44, predelayMs: 20, highpassHz: 240, lowpassHz: 9400, width: 1.0 },
          { mix: 0.15 },
        ),
      ];
    case "cp80-electric-grand":
      return [
        effect("eq", {
          "band1.freqHz": 90,
          "band1.gainDb": -2.5,
          "band2.freqHz": 360,
          "band2.q": 1,
          "band2.gainDb": -1.8,
          "band3.freqHz": 2800,
          "band3.q": 0.8,
          "band3.gainDb": 2.5,
          "band4.freqHz": 7500,
          "band4.gainDb": 2.2,
        }),
        effect("chorus", { rateHz: 0.55, depth: 0.36, delayMs: 11, feedback: 0.08, width: 1.0 }, { mix: 0.24 }),
        effect("compressor", { thresholdDb: -18, ratio: 2.8, attackMs: 8, releaseMs: 140, kneeDb: 5, makeupDb: 4.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.7, damping: 0.45, predelayMs: 18, highpassHz: 260, lowpassHz: 9200, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "rhodes-stage":
      return [
        effect("eq", {
          "band1.freqHz": 65,
          "band1.gainDb": -2,
          "band2.freqHz": 320,
          "band2.q": 0.9,
          "band2.gainDb": -1.2,
          "band3.freqHz": 2600,
          "band3.q": 0.8,
          "band3.gainDb": 1.4,
          "band4.freqHz": 6500,
          "band4.gainDb": 1,
        }),
        effect("chorus", { rateHz: 0.45, depth: 0.35, delayMs: 14, feedback: 0.08, width: 1.0 }, { mix: 0.22 }),
        effect("compressor", { thresholdDb: -18, ratio: 2.4, attackMs: 12, releaseMs: 150, kneeDb: 6, makeupDb: 3 }),
        effect(
          "reverb",
          { decaySeconds: 1.9, damping: 0.5, predelayMs: 18, highpassHz: 200, lowpassHz: 7800, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "wurlitzer-ep200":
      return [
        effect("eq", {
          "band1.freqHz": 85,
          "band1.gainDb": -2,
          "band2.freqHz": 650,
          "band2.q": 0.9,
          "band2.gainDb": 1.2,
          "band3.freqHz": 2400,
          "band3.q": 0.85,
          "band3.gainDb": 1.6,
          "band4.freqHz": 7000,
          "band4.gainDb": 1.2,
        }),
        effect("tape", { driveDb: 1.8, wow: 0.02, flutter: 0.015, toneHz: 6800, outputDb: -0.5 }),
        effect("compressor", { thresholdDb: -18, ratio: 2.6, attackMs: 10, releaseMs: 140, kneeDb: 6, makeupDb: 3 }),
        effect(
          "reverb",
          { decaySeconds: 1.4, damping: 0.52, predelayMs: 14, highpassHz: 220, lowpassHz: 7400, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
    case "pianet-t":
      return [
        effect("eq", {
          "band1.freqHz": 90,
          "band1.gainDb": -2,
          "band2.freqHz": 420,
          "band2.q": 0.9,
          "band2.gainDb": 1,
          "band3.freqHz": 3000,
          "band3.q": 0.85,
          "band3.gainDb": 1.5,
        }),
        effect("chorus", { rateHz: 0.5, depth: 0.3, delayMs: 11, feedback: 0.08, width: 1.0 }, { mix: 0.2 }),
        effect(
          "reverb",
          { decaySeconds: 1.6, damping: 0.52, predelayMs: 16, highpassHz: 210, lowpassHz: 7500, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "tx81z-piano":
      return [
        effect("eq", {
          "band1.freqHz": 95,
          "band1.gainDb": -2.5,
          "band2.freqHz": 320,
          "band2.q": 0.95,
          "band2.gainDb": -1.8,
          "band3.freqHz": 3200,
          "band3.q": 0.8,
          "band3.gainDb": 2,
          "band4.freqHz": 8500,
          "band4.gainDb": 2.2,
        }),
        effect("chorus", { rateHz: 0.7, depth: 0.38, delayMs: 10, feedback: 0.1, width: 1.0 }, { mix: 0.25 }),
        effect("compressor", { thresholdDb: -18, ratio: 3, attackMs: 6, releaseMs: 130, kneeDb: 5, makeupDb: 4 }),
        effect(
          "reverb",
          { decaySeconds: 1.5, damping: 0.4, predelayMs: 18, highpassHz: 300, lowpassHz: 9500, width: 1.0 },
          { mix: 0.15 },
        ),
      ];
    case "salamander-grand":
    case "steinway-grand":
      return [
        effect("stereoImager", { lowHz: 200, highHz: 2400, lowWidth: 0.45, midWidth: 0.92, highWidth: 1.0 }),
        effect("eq", {
          "band1.freqHz": 65,
          "band1.gainDb": -1.5,
          "band3.freqHz": 2400,
          "band3.q": 0.8,
          "band3.gainDb": 0.8,
        }),
        effect(
          "reverb",
          { decaySeconds: 2.8, damping: 0.48, predelayMs: 24, highpassHz: 140, lowpassHz: 9000, width: 1.0 },
          { mix: 0.22 },
        ),
      ];
  }
}
