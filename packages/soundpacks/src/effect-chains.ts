import { effect, type EffectRef } from "@oxitone/core";
import { buildDrumkitEffects } from "./drum-effects.js";
import { buildModernAndWorldEffects } from "./modern-world-effects.js";
import { buildPianoEffects } from "./piano-effects.js";
import type { SoundpackId } from "./types.js";

/** Return curated built-in insert effect chains tailored per soundpack. */
export function buildSoundpackEffects(id: SoundpackId): EffectRef[] {
  switch (id) {
    case "studio-jazz-kit":
    case "lofi-acoustic-kit":
    case "vintage-rock-kit":
    case "modern-rock-kit":
    case "brush-indie-kit":
    case "analog-808-kit":
    case "synth-electro-kit":
    case "world-percussion-kit":
    case "modern-edm-kit":
      return buildDrumkitEffects(id);
    case "overdrive-guitar":
    case "distortion-guitar":
    case "steel-guitar":
    case "lately-bass":
    case "jazz-bass":
    case "growl-bass":
    case "electric-upright-bass":
    case "soprano-saxophone":
    case "alto-saxophone":
    case "baritone-saxophone":
    case "handpan":
    case "accordion":
    case "dan-tranh":
    case "harmonica":
    case "balafon":
    case "wine-glasses":
    case "analog-brass":
    case "string-machine":
    case "synth-choir":
    case "sweep-pad":
    case "clavinet":
    case "celesta":
      return buildModernAndWorldEffects(id);
    case "salamander-grand":
    case "steinway-grand":
    case "pop-grand":
    case "concert-hall-grand":
    case "kawai-grand":
    case "cp80-electric-grand":
    case "rhodes-stage":
    case "wurlitzer-ep200":
    case "pianet-t":
    case "tx81z-piano":
    case "living-room-upright":
    case "studio-upright":
    case "una-corda-soft":
    case "felt-piano":
    case "vintage-upright":
    case "fm-electric-piano":
      return buildPianoEffects(id);
    case "harpsichord":
      return [
        effect("tape", { driveDb: 2.6, wow: 0.06, flutter: 0.04, toneHz: 5800, outputDb: -0.5 }),
        effect(
          "reverb",
          { decaySeconds: 1.3, damping: 0.6, predelayMs: 12, highpassHz: 200, lowpassHz: 5800, width: 1.0 },
          { mix: 0.15 },
        ),
      ];
    case "clean-electric-guitar":
      return [
        effect("chorus", { rateHz: 0.65, depth: 0.42, delayMs: 12, feedback: 0.1, width: 1.0 }, { mix: 0.28 }),
        effect(
          "reverb",
          { decaySeconds: 1.8, damping: 0.45, predelayMs: 16, highpassHz: 180, lowpassHz: 8500, width: 1.0 },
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
          { decaySeconds: 1.6, damping: 0.58, predelayMs: 15, highpassHz: 200, lowpassHz: 5500, width: 1.0 },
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
        ...(id === "marimba"
          ? [effect("stereoImager", { lowHz: 220, highHz: 2400, lowWidth: 0.45, midWidth: 0.92, highWidth: 1.0 })]
          : []),
        effect("eq", { "band1.freqHz": 90, "band1.gainDb": -2 }),
        effect(
          "reverb",
          { decaySeconds: 2.0, damping: 0.52, predelayMs: 18, highpassHz: 190, lowpassHz: 8500, width: 1.0 },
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
          { decaySeconds: 2.3, damping: 0.55, predelayMs: 24, highpassHz: 120, lowpassHz: 6000, width: 1.0 },
          { mix: 0.16 },
        ),
      ];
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
          { decaySeconds: 2.8, damping: 0.48, predelayMs: 24, highpassHz: 140, lowpassHz: 9000, width: 1.0 },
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
          { decaySeconds: 2.6, damping: 0.52, predelayMs: 26, highpassHz: 180, lowpassHz: 8000, width: 1.0 },
          { mix: 0.2 },
        ),
      ];
    case "flute":
    case "clarinet":
    case "oboe":
    case "bassoon":
    case "tenor-saxophone":
      return [
        ...(id === "tenor-saxophone"
          ? [effect("stereoImager", { lowHz: 220, highHz: 2400, lowWidth: 0.45, midWidth: 0.92, highWidth: 1.0 })]
          : []),
        effect("eq", { "band1.freqHz": 110, "band1.gainDb": -2.2, "band4.freqHz": 8500, "band4.gainDb": -1 }),
        effect(
          "reverb",
          { decaySeconds: 2.3, damping: 0.55, predelayMs: 20, highpassHz: 200, lowpassHz: 7500, width: 1.0 },
          { mix: 0.19 },
        ),
      ];
    case "french-horn":
    case "trumpet":
    case "trombone":
    case "tuba":
      return [
        ...(id === "tuba"
          ? [effect("stereoImager", { lowHz: 250, highHz: 2400, lowWidth: 0.35, midWidth: 0.85, highWidth: 1.0 })]
          : []),
        effect("eq", {
          "band1.freqHz": 75,
          "band1.gainDb": -2,
          "band3.freqHz": 2200,
          "band3.q": 0.9,
          "band3.gainDb": -0.8,
        }),
        effect(
          "reverb",
          { decaySeconds: 2.5, damping: 0.5, predelayMs: 24, highpassHz: 170, lowpassHz: 7800, width: 1.0 },
          { mix: 0.2 },
        ),
      ];
  }
}
