import type { NoiseOptions } from "@oxitone/protocol";
import { motionPresets } from "./motion.js";
import type { SynthPresetSummary } from "../preset-summary.js";

export type NoisePresetId =
  | keyof typeof motionPresets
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
      filter: { type: "off" },
      amp: { attack: 0.002, decay: 0.1, sustain: 1, release: 0.08 },
      level: 0.11,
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
      filter: { type: "off" },
      amp: { attack: 0.001, decay: 0.08, sustain: 1, release: 0.05 },
      level: 0.11,
    },
    level: 0.85,
  },
  edmWhiteRiser: {
    summary: {
      id: "edmWhiteRiser",
      name: "EDM White Riser",
      category: "fx",
      description: "A 16-beat white band-pass rise with a soft pulse and a short release.",
    },
    options: {
      color: "white",
      density: 1,
      width: 0.95,
      filter: { type: "bandpass", cutoff: 320, resonance: 0.35, lowCutHz: 145 },
      sweep: { beats: 16, toHz: 11800, curve: 0.19, fade: 0.72 },
      lfo: { shape: "sine", rateHz: 5, level: 0.07 },
      amp: { attack: 0.03, sustain: 1, release: 0.16 },
      level: 0.86,
    },
    level: 0.85,
  },
  whiteImpactFall: {
    summary: {
      id: "whiteImpactFall",
      name: "White Impact Downlifter",
      category: "fx",
      description: "Broadband downbeat impact descending into a dark eight-beat wash.",
    },
    options: {
      color: "white",
      density: 1,
      width: 1,
      filter: { type: "lowpass", cutoff: 16000, resonance: 0.11, lowCutHz: 125 },
      sweep: { beats: 8, toHz: 380, curve: -0.24, fade: -1 },
      amp: { attack: 0.004, sustain: 1, release: 0.65 },
      level: 0.31,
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
    level: 0.24,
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
    level: 0.6,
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
      filter: { type: "lowpass", cutoff: 4200, resonance: 0.1, lowCutHz: 45 },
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
  ...motionPresets,
};
