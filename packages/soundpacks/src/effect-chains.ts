import { effect, type EffectRef } from "@oxitone/core";
import { buildDrumkitEffects } from "./drum-effects.js";
import type { SoundpackId } from "./types.js";

/** Return curated built-in insert effect chains tailored per soundpack. */
export function buildSoundpackEffects(id: SoundpackId): EffectRef[] {
  switch (id) {
    case "studio-jazz-kit":
    case "lofi-acoustic-kit":
    case "vintage-rock-kit":
    case "brush-indie-kit":
    case "analog-808-kit":
    case "synth-electro-kit":
    case "world-percussion-kit":
      return buildDrumkitEffects(id);
    case "felt-piano":
      return [
        effect("transientShaper", { attackDb: -4.5, sustainDb: 2, attackMs: 8, releaseMs: 180 }),
        effect("filter", { mode: 0, slope: 0, cutoffHz: 2200, resonance: 0.707 }),
        effect("tape", { driveDb: 2.2, wow: 0.05, flutter: 0.03, toneHz: 4200, outputDb: -1 }),
        effect(
          "reverb",
          { decaySeconds: 2.3, damping: 0.68, predelayMs: 18, highpassHz: 180, lowpassHz: 4800, width: 1.15 },
          { mix: 0.2 },
        ),
      ];
    case "una-corda-soft":
      return [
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
          { decaySeconds: 2.1, damping: 0.6, predelayMs: 15, highpassHz: 180, lowpassHz: 6000, width: 1.1 },
          { mix: 0.18 },
        ),
      ];
    case "living-room-upright":
    case "studio-upright":
      return [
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
          { decaySeconds: 1.4, damping: 0.55, predelayMs: 12, highpassHz: 200, lowpassHz: 6800, width: 1.05 },
          { mix: 0.14 },
        ),
      ];
    case "vintage-upright":
    case "harpsichord":
      return [
        effect("tape", { driveDb: 2.6, wow: 0.06, flutter: 0.04, toneHz: 5800, outputDb: -0.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.3, damping: 0.6, predelayMs: 12, highpassHz: 200, lowpassHz: 5800, width: 1.05 },
          { mix: 0.15 },
        ),
      ];
    case "fm-electric-piano":
    case "clean-electric-guitar":
      return [
        effect("chorus", { rateHz: 0.65, depth: 0.42, delayMs: 12, feedback: 0.1, width: 1.25 }, { mix: 0.28 }),
        effect(
          "reverb",
          { decaySeconds: 1.8, damping: 0.45, predelayMs: 16, highpassHz: 180, lowpassHz: 8500, width: 1.2 },
          { mix: 0.16 },
        ),
      ];
    case "jazz-electric-guitar":
      return [
        effect("eq", {
          "band1.freqHz": 110,
          "band1.gainDb": -2,
          "band2.freqHz": 380,
          "band2.q": 0.8,
          "band2.gainDb": 1.2,
        }),
        effect("compressor", { thresholdDb: -16, ratio: 2.2, attackMs: 12, releaseMs: 140, makeupDb: 1 }),
        effect(
          "reverb",
          { decaySeconds: 1.6, damping: 0.58, predelayMs: 15, highpassHz: 200, lowpassHz: 5500 },
          { mix: 0.15 },
        ),
      ];
    case "classical-guitar":
    case "ukulele":
    case "kalimba":
    case "concert-harp":
    case "vibraphone":
    case "marimba":
    case "xylophone":
    case "glockenspiel":
      return [
        effect("eq", { "band1.freqHz": 90, "band1.gainDb": -2 }),
        effect(
          "reverb",
          { decaySeconds: 2.0, damping: 0.52, predelayMs: 18, highpassHz: 190, lowpassHz: 8500, width: 1.15 },
          { mix: 0.18 },
        ),
      ];
    case "finger-electric-bass":
    case "picked-electric-bass":
      return [
        effect("eq", {
          "band1.freqHz": 45,
          "band1.gainDb": 1,
          "band3.freqHz": 1200,
          "band3.q": 0.9,
          "band3.gainDb": 1,
        }),
        effect("compressor", { thresholdDb: -16, ratio: 3.2, attackMs: 8, releaseMs: 120, kneeDb: 6, makeupDb: 1.5 }),
      ];
    case "contrabass-sustain":
    case "contrabass-pizzicato":
    case "timpani":
      return [
        effect("eq", { "band1.freqHz": 40, "band1.gainDb": -1.5 }),
        effect(
          "reverb",
          { decaySeconds: 2.3, damping: 0.55, predelayMs: 24, highpassHz: 120, lowpassHz: 6000, width: 1.1 },
          { mix: 0.16 },
        ),
      ];
    case "salamander-grand":
    case "steinway-grand":
    case "pipe-organ":
    case "tubular-bells":
      return [
        effect("eq", {
          "band1.freqHz": 65,
          "band1.gainDb": -1.5,
          "band3.freqHz": 2400,
          "band3.q": 0.8,
          "band3.gainDb": 0.8,
        }),
        effect(
          "reverb",
          { decaySeconds: 2.8, damping: 0.48, predelayMs: 24, highpassHz: 140, lowpassHz: 9000, width: 1.2 },
          { mix: 0.22 },
        ),
      ];
    case "violin-section-sustain":
    case "violin-section-pizzicato":
    case "solo-violin":
    case "viola-section-sustain":
    case "viola-section-pizzicato":
    case "cello-section-sustain":
    case "cello-section-pizzicato":
      return [
        effect("eq", { "band1.freqHz": 85, "band1.gainDb": -2, "band4.freqHz": 7200, "band4.gainDb": -1 }),
        effect(
          "reverb",
          { decaySeconds: 2.6, damping: 0.52, predelayMs: 26, highpassHz: 180, lowpassHz: 8000, width: 1.25 },
          { mix: 0.2 },
        ),
      ];
    case "flute":
    case "clarinet":
    case "oboe":
    case "bassoon":
    case "tenor-saxophone":
      return [
        effect("eq", { "band1.freqHz": 110, "band1.gainDb": -2.2, "band4.freqHz": 8500, "band4.gainDb": -1 }),
        effect(
          "reverb",
          { decaySeconds: 2.3, damping: 0.55, predelayMs: 20, highpassHz: 200, lowpassHz: 7500, width: 1.1 },
          { mix: 0.19 },
        ),
      ];
    case "french-horn":
    case "trumpet":
    case "trombone":
    case "tuba":
      return [
        effect("eq", {
          "band1.freqHz": 75,
          "band1.gainDb": -2,
          "band3.freqHz": 2200,
          "band3.q": 0.9,
          "band3.gainDb": -0.8,
        }),
        effect(
          "reverb",
          { decaySeconds: 2.5, damping: 0.5, predelayMs: 24, highpassHz: 170, lowpassHz: 7800, width: 1.15 },
          { mix: 0.2 },
        ),
      ];
  }
}
