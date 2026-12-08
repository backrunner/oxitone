import { effect, type EffectRef } from "@oxitone/core";
import type { DrumKitSoundpackId } from "./types.js";

/** Return curated built-in insert effect chains tailored per drum kit pack. */
export function buildDrumkitEffects(id: DrumKitSoundpackId): EffectRef[] {
  switch (id) {
    case "studio-jazz-kit":
      return [
        effect("eq", {
          "band1.freqHz": 55,
          "band1.gainDb": 1,
          "band2.freqHz": 380,
          "band2.q": 1.1,
          "band2.gainDb": -1.5,
          "band4.freqHz": 8500,
          "band4.gainDb": 1.2,
        }),
        effect("compressor", { thresholdDb: -16, ratio: 2.5, attackMs: 14, releaseMs: 120, kneeDb: 6, makeupDb: 1.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.2, damping: 0.55, predelayMs: 14, highpassHz: 220, lowpassHz: 7200, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
    case "lofi-acoustic-kit":
      return [
        effect("tape", { driveDb: 4.5, wow: 0.08, flutter: 0.05, toneHz: 4600, outputDb: -1 }),
        effect("compressor", { thresholdDb: -18, ratio: 3.5, attackMs: 10, releaseMs: 110, kneeDb: 4, makeupDb: 2 }),
        effect(
          "reverb",
          { decaySeconds: 0.9, damping: 0.72, predelayMs: 10, highpassHz: 240, lowpassHz: 4200, width: 0.95 },
          { mix: 0.16 },
        ),
      ];
    case "vintage-rock-kit":
      return [
        effect("transientShaper", { attackDb: 3.0, sustainDb: 1.5, attackMs: 10, releaseMs: 160 }),
        effect("compressor", { thresholdDb: -15, ratio: 4.0, attackMs: 18, releaseMs: 130, kneeDb: 4, makeupDb: 2.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.6, damping: 0.5, predelayMs: 22, highpassHz: 180, lowpassHz: 6800, width: 1.0 },
          { mix: 0.18 },
        ),
      ];
    case "brush-indie-kit":
      return [
        effect("eq", {
          "band1.freqHz": 70,
          "band1.gainDb": 0.8,
          "band4.freqHz": 9500,
          "band4.gainDb": 1.4,
        }),
        effect("tape", { driveDb: 1.8, wow: 0.02, flutter: 0.01, toneHz: 8500, outputDb: -0.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.4, damping: 0.52, predelayMs: 16, highpassHz: 200, lowpassHz: 8000, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
    case "analog-808-kit":
      return [
        effect("saturator", { driveDb: 3.0, outputDb: -0.8, curve: 0 }),
        effect("transientShaper", { attackDb: 2.0, sustainDb: 0, attackMs: 6, releaseMs: 120 }),
        effect("compressor", { thresholdDb: -14, ratio: 3.0, attackMs: 12, releaseMs: 100, kneeDb: 4, makeupDb: 1.5 }),
      ];
    case "synth-electro-kit":
      return [
        effect("transientShaper", { attackDb: 2.5, sustainDb: -1.0, attackMs: 5, releaseMs: 110 }),
        effect("compressor", { thresholdDb: -15, ratio: 3.2, attackMs: 8, releaseMs: 110, kneeDb: 5, makeupDb: 1.8 }),
        effect(
          "reverb",
          { decaySeconds: 1.0, damping: 0.5, predelayMs: 12, highpassHz: 260, lowpassHz: 8200, width: 1.0 },
          { mix: 0.12 },
        ),
      ];
    case "world-percussion-kit":
      return [
        effect("eq", { "band1.freqHz": 80, "band1.gainDb": -1.5, "band4.freqHz": 7500, "band4.gainDb": 1.0 }),
        effect("compressor", { thresholdDb: -18, ratio: 2.2, attackMs: 12, releaseMs: 130, kneeDb: 6, makeupDb: 1.2 }),
        effect(
          "reverb",
          { decaySeconds: 1.5, damping: 0.48, predelayMs: 18, highpassHz: 200, lowpassHz: 7800, width: 1.0 },
          { mix: 0.17 },
        ),
      ];
    case "modern-edm-kit":
      // The one-shots are already compressed. Shape the attack and hold the peaks, no room.
      return [
        effect("transientShaper", { attackDb: 2, sustainDb: -0.5, attackMs: 4, releaseMs: 100 }),
        effect("clipper", { mode: 0, driveDb: 2, outputDb: -2 }),
      ];
    case "modern-rock-kit":
      // Raw unprocessed close-mic + overhead rock drums: punchy EQ, transient snap, glue compression, tight live room.
      return [
        effect("eq", {
          "band1.freqHz": 55,
          "band1.gainDb": 1.5,
          "band2.freqHz": 340,
          "band2.q": 1.1,
          "band2.gainDb": -2.0,
          "band3.freqHz": 4200,
          "band3.q": 0.8,
          "band3.gainDb": 1.5,
          "band4.freqHz": 9500,
          "band4.gainDb": 1.2,
        }),
        effect("transientShaper", { attackDb: 2.5, sustainDb: 0.5, attackMs: 8, releaseMs: 140 }),
        effect("compressor", { thresholdDb: -16, ratio: 3.5, attackMs: 16, releaseMs: 110, kneeDb: 5, makeupDb: 2.2 }),
        effect(
          "reverb",
          { decaySeconds: 1.15, damping: 0.52, predelayMs: 16, highpassHz: 200, lowpassHz: 7500, width: 1.0 },
          { mix: 0.14 },
        ),
      ];
  }
}
