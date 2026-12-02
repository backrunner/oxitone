import type { EffectRef, NoiseOptions } from "@oxitone/protocol";
import { effect } from "../channels/effects.js";
import type { SynthPresetSummary } from "./wavetable-preset-types.js";

export type NoisePresetId =
  | "pureWhiteNoise"
  | "monoWhiteUtility"
  | "edmWhiteRiser"
  | "whiteImpactFall"
  | "snareWireSnap"
  | "airyHatSizzle"
  | "warmPinkTapeBed"
  | "vinylDustCrackle";

export interface NoisePresetEntry {
  readonly summary: SynthPresetSummary<NoisePresetId>;
  readonly options: NoiseOptions;
  readonly level?: number;
}

export const NOISE_PRESETS: Record<NoisePresetId, NoisePresetEntry> = {
  pureWhiteNoise: {
    summary: {
      id: "pureWhiteNoise",
      name: "Pure White Noise",
      category: "fx",
      description: "Full-bandwidth stereo white noise with clean gate envelope.",
    },
    options: {
      color: "white",
      density: 1,
      width: 1,
      filter: { type: "lowpass", cutoff: 20_000, resonance: 0 },
      amp: { attack: 0.002, decay: 0.1, sustain: 1, release: 0.08 },
      level: 0.8,
    },
    level: 0.85,
  },
  monoWhiteUtility: {
    summary: {
      id: "monoWhiteUtility",
      name: "Mono White Reference",
      category: "fx",
      description: "Zero-width center-mono white noise for transient layering and testing.",
    },
    options: {
      color: "white",
      density: 1,
      width: 0,
      filter: { type: "lowpass", cutoff: 20_000, resonance: 0 },
      amp: { attack: 0.001, decay: 0.08, sustain: 1, release: 0.05 },
      level: 0.8,
    },
    level: 0.85,
  },
  edmWhiteRiser: {
    summary: {
      id: "edmWhiteRiser",
      name: "EDM White Riser",
      category: "fx",
      description: "Band-swept stereo white noise buildup rising across 4 bars.",
    },
    options: {
      color: "white",
      density: 1,
      width: 0.95,
      filter: { type: "bandpass", cutoff: 260, resonance: 0.55 },
      filterEnvelope: { attack: 3.5, decay: 0.5, sustain: 1, release: 0.5, amount: 64 },
      lfo: { shape: "sine", rateHz: 5, level: 0.12 },
      amp: { attack: 1.5, decay: 0.2, sustain: 1, release: 0.6 },
      level: 0.85,
    },
    level: 0.85,
  },
  whiteImpactFall: {
    summary: {
      id: "whiteImpactFall",
      name: "White Impact Downlifter",
      category: "fx",
      description: "Explosive broadband burst sweeping downward into a cavernous wash.",
    },
    options: {
      color: "white",
      density: 1,
      width: 1,
      filter: { type: "lowpass", cutoff: 16_000, resonance: 0.45 },
      filterEnvelope: { attack: 0.005, decay: 3.2, sustain: 0.05, release: 1.2, amount: -58 },
      amp: { attack: 0.004, decay: 3.2, sustain: 0, release: 1.2 },
      level: 0.95,
    },
    level: 0.88,
  },
  snareWireSnap: {
    summary: {
      id: "snareWireSnap",
      name: "Snare Wire Snap",
      category: "percussion",
      description: "Tight highpassed white burst tuned for crisp electronic snare buzz.",
    },
    options: {
      color: "white",
      density: 1,
      width: 0.35,
      filter: { type: "highpass", cutoff: 1400, resonance: 0.25 },
      filterEnvelope: { attack: 0.001, decay: 0.12, sustain: 0.1, release: 0.08, amount: 24 },
      amp: { attack: 0.001, decay: 0.14, sustain: 0, release: 0.09 },
      level: 0.95,
    },
    level: 0.9,
  },
  airyHatSizzle: {
    summary: {
      id: "airyHatSizzle",
      name: "Airy Hat Sizzle",
      category: "percussion",
      description: "Bright blue-tilted noise sheen for hi-hats, shakers, and top layers.",
    },
    options: {
      color: "blue",
      density: 1,
      width: 0.6,
      filter: { type: "highpass", cutoff: 5800, resonance: 0.2 },
      amp: { attack: 0.001, decay: 0.08, sustain: 0, release: 0.05 },
      level: 0.9,
    },
    level: 0.85,
  },
  warmPinkTapeBed: {
    summary: {
      id: "warmPinkTapeBed",
      name: "Warm Pink Tape Bed",
      category: "texture",
      description: "Soft analog pink noise carpet with subtle slow filter drift.",
    },
    options: {
      color: "pink",
      density: 0.92,
      width: 0.85,
      filter: { type: "lowpass", cutoff: 4200, resonance: 0.1 },
      lfo: { shape: "sine", rateHz: 0.25, cutoff: 4, level: 0.06 },
      amp: { attack: 0.35, decay: 0.8, sustain: 0.9, release: 1.2 },
      level: 0.75,
    },
    level: 0.8,
  },
  vinylDustCrackle: {
    summary: {
      id: "vinylDustCrackle",
      name: "Vinyl Dust Crackle",
      category: "texture",
      description: "Sparse lo-fi vinyl static impulses for warm atmospheric dust.",
    },
    options: {
      color: "crackle",
      density: 0.22,
      width: 0.7,
      filter: { type: "bandpass", cutoff: 3400, resonance: 0.25 },
      amp: { attack: 0.02, decay: 0.2, sustain: 1, release: 0.2 },
      level: 0.9,
    },
    level: 0.78,
  },
};

/** Curated built-in insert effect chain tailored to each noise preset. */
export function noisePresetEffects(id: NoisePresetId): EffectRef[] {
  switch (id) {
    case "pureWhiteNoise":
    case "monoWhiteUtility":
      return [];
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
