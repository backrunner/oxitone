import type { WavetablePresetEntry } from "../preset-types.js";

export const PAD_KEYS_PRESETS: Pick<
  Record<import("../preset-types.js").WavetablePresetId, WavetablePresetEntry>,
  "serumPluck" | "vocalFormantPad" | "crystalGlassBell" | "vintagePwmBrass" | "dreamyKeys" | "evolvingHaloPad"
> = {
  serumPluck: {
    level: 2.0,
    summary: {
      id: "serumPluck",
      name: "Serum Pluck",
      category: "pluck",
      description: "Crisp progressive-house snappy envelope pluck with PWM & glass layers.",
    },
    options: {
      level: 1.35,
      oscA: { bank: "pwm", position: 0.22, unison: 5, detune: 14, spread: 0.65, phaseSpread: 0.6 },
      oscB: { bank: "glassBell", position: 0.55, octave: 1, unison: 3, detune: 10, level: 0.45 },
      mix: 0.36,
      filter: { type: "lowpass", cutoff: 260, resonance: 0.24 },
      filterEnvelope: { attack: 0.001, decay: 0.24, sustain: 0.05, release: 0.18, amount: 42, decayCurve: -0.7 },
      amp: { attack: 0.001, decay: 0.28, sustain: 0.0, release: 0.22, decayCurve: -0.5 },
    },
  },
  vocalFormantPad: {
    level: 0.228,
    summary: {
      id: "vocalFormantPad",
      name: "Vocal Formant Pad",
      category: "pad",
      description: "Warm choral/vowel evolving pad scanning both Vowel and Analog banks slowly.",
    },
    options: {
      oscA: { bank: "vowel", position: 0.3, unison: 6, detune: 18, spread: 0.85, phaseSpread: 0.8 },
      oscB: { bank: "analog", position: 0.18, unison: 5, detune: 14, spread: 0.75 },
      mix: 0.42,
      filter: { type: "lowpass", cutoff: 2600, resonance: 0.18 },
      lfo: { shape: "sine", rateHz: 0.22, positionA: 0.45 },
      lfo2: { shape: "triangle", rateHz: 0.17 },
      modulation: [{ source: "lfo2", target: "positionB", amount: 0.25 }],
      amp: { attack: 0.42, decay: 0.8, sustain: 0.85, release: 1.1 },
    },
  },
  crystalGlassBell: {
    level: 1.167,
    summary: {
      id: "crystalGlassBell",
      name: "Crystal Glass Bell",
      category: "mallet",
      description: "Glistening FM/Glass wavetable bell with high shimmer partials and bell decay.",
    },
    options: {
      oscA: { bank: "glassBell", position: 0.4, unison: 3, detune: 8, spread: 0.55 },
      oscB: { wave: "glass", octave: 1, level: 0.55 },
      mix: 0.38,
      fm: 0.18,
      filter: { type: "lowpass", cutoff: 4200, resonance: 0.15 },
      filterEnvelope: { attack: 0.001, decay: 0.9, sustain: 0.15, release: 0.8, amount: 24 },
      amp: { attack: 0.002, decay: 1.3, sustain: 0.05, release: 0.95, decayCurve: -0.45 },
    },
  },
  vintagePwmBrass: {
    level: 0.382,
    summary: {
      id: "vintagePwmBrass",
      name: "Vintage PWM Brass",
      category: "keys",
      description: "Warm 80s analog polybrass using PWM duty modulation and gentle filter bloom.",
    },
    options: {
      oscA: { bank: "pwm", position: 0.25, unison: 4, detune: 15, spread: 0.7, phaseSpread: 0.5 },
      oscB: { bank: "analog", position: 0.45, pitch: -0.06, unison: 3, detune: 11, spread: 0.6 },
      mix: 0.48,
      filter: { type: "lowpass", cutoff: 750, resonance: 0.16 },
      filterEnvelope: { attack: 0.055, decay: 0.5, sustain: 0.55, release: 0.35, amount: 28 },
      lfo: { shape: "sine", rateHz: 0.75, positionA: 0.35, pitch: 0.08 },
      amp: { attack: 0.038, decay: 0.3, sustain: 0.86, release: 0.34 },
    },
  },
  dreamyKeys: {
    level: 0.256,
    summary: {
      id: "dreamyKeys",
      name: "Dreamy Tonewheel Keys",
      category: "keys",
      description: "Silky Drawbar & Sine hybrid keys with subtle vibrato and warm lowpass.",
    },
    options: {
      oscA: { bank: "organDrawbar", position: 0.32, unison: 3, detune: 10, spread: 0.5 },
      oscB: { wave: "triangle", octave: 1, level: 0.35 },
      mix: 0.25,
      filter: { type: "lowpass", cutoff: 3400, resonance: 0.12 },
      lfo: { shape: "sine", rateHz: 4.5, pitch: 0.06, positionA: 0.12 },
      amp: { attack: 0.006, decay: 0.7, sustain: 0.55, release: 0.42 },
    },
  },
  evolvingHaloPad: {
    level: 0.521,
    summary: {
      id: "evolvingHaloPad",
      name: "Evolving Halo Pad",
      category: "pad",
      description: "Lush atmospheric shimmer pad blending Glass Bell & Supersaw clusters.",
    },
    options: {
      oscA: { bank: "glassBell", position: 0.65, unison: 6, detune: 18, spread: 0.9, phaseSpread: 1 },
      oscB: { bank: "supersawCluster", position: 0.28, octave: -1, unison: 6, detune: 16, spread: 0.8 },
      mix: 0.52,
      filter: { type: "lowpass", cutoff: 1800, resonance: 0.15 },
      lfo: { shape: "sine", rateHz: 0.18, positionA: 0.35, cutoff: 14 },
      amp: { attack: 0.55, decay: 1.0, sustain: 0.88, release: 1.4 },
    },
  },
};
