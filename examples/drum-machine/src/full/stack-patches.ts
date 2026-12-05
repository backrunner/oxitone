import { additive, noise, wavetable } from "@oxitone/core";

/** Wide dual-cluster stadium supersaw carrying the main drop chord wall. */
export const skyChords = () =>
  wavetable({
    oscA: { bank: "supersawCluster", position: 0.62, unison: 9, detune: 24, spread: 0.96, phaseSpread: 0.88 },
    oscB: {
      bank: "supersawCluster",
      position: 0.34,
      octave: 1,
      unison: 5,
      detune: 17,
      spread: 0.82,
      phaseSpread: 0.71,
      level: 0.52,
    },
    mix: 0.34,
    noise: { level: 0.018 },
    filter: { cutoff: 11800, resonance: 0.04 },
    filterEnvelope: { amount: 6, attack: 0.005, decay: 0.32, sustain: 0.55, release: 0.14, decayCurve: -0.35 },
    amp: { attack: 0.005, decay: 0.18, sustain: 0.95, release: 0.11, releaseCurve: -0.45 },
    lfo: { rateHz: 140 / 60 / 8, positionA: 0.05 },
    lfo2: { shape: "triangle", rateHz: 0.31 },
    modulation: [
      { source: "lfo2", target: "positionB", amount: 0.06 },
      { source: "velocity", target: "cutoff", amount: 0.08 },
      { source: "noteRandom", target: "pan", amount: 0.04 },
    ],
  });

/** Focused mid-register analog + PWM body so the wide supersaw stack never hollows in the center. */
export const chordBody = () =>
  wavetable({
    oscA: { bank: "analog", position: 0.38, unison: 4, detune: 10, spread: 0.34, phaseSpread: 0.45 },
    oscB: {
      bank: "pwm",
      position: 0.44,
      octave: 0,
      unison: 3,
      detune: 7,
      spread: 0.28,
      phaseSpread: 0.33,
      level: 0.58,
    },
    mix: 0.38,
    filter: { cutoff: 4400, resonance: 0.05 },
    filterEnvelope: { amount: 8, attack: 0.004, decay: 0.26, sustain: 0.4, release: 0.12 },
    amp: { attack: 0.006, decay: 0.28, sustain: 0.78, release: 0.12, decayCurve: -0.3 },
  });

/** Shimmering upper-register PWM + glass-bell chord air above 1.1 kHz. */
export const pulseChords = () =>
  wavetable({
    oscA: { bank: "pwm", position: 0.32, unison: 5, detune: 15, spread: 0.92, phaseSpread: 0.68 },
    oscB: { bank: "glassBell", position: 0.48, octave: 1, unison: 3, detune: 9, spread: 0.78, level: 0.44 },
    mix: 0.32,
    filter: { cutoff: 13800, resonance: 0.05 },
    amp: { attack: 0.005, decay: 0.22, sustain: 0.78, release: 0.09 },
    lfo: { rateHz: 140 / 60 / 2, positionA: 0.14 },
  });

/** Aggressive hard-sync transient stab giving every chord onset crisp midrange bite. */
export const chordEdge = () =>
  wavetable({
    oscA: { bank: "hardSync", position: 0.38, warpMode: "sync", warp: 0.22, unison: 3, detune: 11, spread: 0.52 },
    oscB: { wave: "saw", level: 0.65, octave: 0, unison: 2, detune: 6, spread: 0.35 },
    mix: 0.36,
    filter: { cutoff: 3400, resonance: 0.14 },
    filterEnvelope: { amount: 18, attack: 0.002, decay: 0.18, sustain: 0.12, release: 0.07, decayCurve: -0.5 },
    amp: { attack: 0.002, decay: 0.22, sustain: 0.22, release: 0.06, decayCurve: -0.45 },
    modEnvelope: { attack: 0, decay: 0.2, sustain: 0, release: 0.06, decayCurve: -0.5 },
    modulation: [{ source: "modEnv", target: "positionA", amount: 0.42 }],
  });

/** 28-partial vocal-formant choir layer adding human warmth inside drops and breakdowns. */
export const choirPad = () =>
  additive({
    partials: 28,
    rolloff: 0.94,
    fundamental: 1.08,
    formant: { center: 1080, width: 0.44, depth: 0.88 },
    shimmer: 0.36,
    spread: 0.82,
    lfo: { shape: "sine", rateHz: 0.38, formant: 15, evenOdd: 0.22 },
    amp: { attack: 0.03, decay: 0.4, sustain: 0.88, release: 0.16 },
  });

/** Dedicated uncorrelated stereo white-noise sustain gated to drop chord rhythms. */
export const dropNoiseWall = () =>
  noise({
    color: "white",
    density: 1,
    width: 1,
    seed: 707,
    filter: { type: "highpass", cutoff: 3600, resonance: 0.12 },
    lfo: { shape: "sine", rateHz: 140 / 60 / 2, cutoff: 6 },
    amp: { attack: 0.005, decay: 0.14, sustain: 0.88, release: 0.08 },
    level: 0.85,
  });

/** 24-partial combed spectral halo (reaching Nyquist in its high register) lifting Drop II climax. */
export const halo = () =>
  additive({
    partials: 24,
    rolloff: 0.86,
    comb: 0.48,
    shimmer: 0.52,
    formant: { center: 2200, width: 0.62, depth: 0.48 },
    lfo: { shape: "triangle", rateHz: 0.26, formant: 16, evenOdd: 0.32 },
    spread: 0.95,
    amp: { attack: 0.18, decay: 0.65, sustain: 0.72, release: 0.45 },
  });

/** Evolving vowel + analog atmospheric pad bridging builds, breaks, and reprises. */
export const skyPad = () =>
  wavetable({
    oscA: { bank: "vowel", position: 0.28, unison: 6, detune: 17, spread: 0.94, phaseSpread: 0.78 },
    oscB: { bank: "analog", position: 0.22, octave: 1, unison: 4, detune: 13, spread: 0.8, level: 0.5 },
    mix: 0.36,
    noise: { level: 0.008 },
    filter: { cutoff: 2600, resonance: 0.06 },
    amp: { attack: 0.48, decay: 0.4, sustain: 0.76, release: 0.85, attackCurve: -0.25 },
    lfo: { rateHz: 140 / 60 / 16, positionA: 0.28, cutoff: 6 },
    lfo2: { shape: "triangle", rateHz: 0.19 },
    modulation: [{ source: "lfo2", target: "positionB", amount: 0.22 }],
  });
