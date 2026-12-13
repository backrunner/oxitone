import { wavetable } from "@oxitone/core";

// Spread the harmonics going into the vowel filters. Keep an unshifted saw
// at the centre of the stack and a single square underneath it.
export const talkStack = { unison: 5, detune: 10, spread: 0.35, phaseSpread: 0.2, level: 0.45 };

// The vowel and the octave above it bend and let go together.
const articulation = {
  voiceMode: "mono",
  modEnvelope: { attack: 0.001, decay: 0.045, sustain: 0, release: 0.02 },
  amp: { attack: 0.002, decay: 0.1, sustain: 1, release: 0.012 },
} as const;
const onset = { source: "modEnv", target: "pitch", amount: 0.14 } as const;

export const talkGrowl = () =>
  wavetable({
    oscA: { wave: "saw", ...talkStack },
    oscB: { wave: "square", level: talkStack.level },
    mix: 0.25,
    ...articulation,
    filter: { cutoff: 480, resonance: 0.1 },
    macros: [0, 0, 1],
    modulation: [onset, { source: "macro3", target: "cutoff", amount: 1 }],
  });

/** The score sits an octave above Pressure. Run the pulse at the root
 * so its third and fifth harmonics fall between the saw's partials.
 * Blend in their sum and difference tones as the vowel opens. */
export const surgeBass = () =>
  wavetable({
    oscA: {
      bank: "supersawCluster",
      position: 0.16,
      unison: 5,
      detune: 11,
      phaseSpread: 0.33,
      spread: 0.42,
      warpMode: "bend",
      warp: 0.09,
    },
    oscB: {
      wave: "square",
      octave: -1,
      warpMode: "asymmetric",
      warp: 0.025,
      unison: 1,
      phase: 0.16,
      level: 1,
    },
    mix: 0.51,
    ring: 0.05,
    voiceMode: "mono",
    filter: { cutoff: 430, resonance: 0.15 },
    filterEnvelope: { amount: 12, attack: 0.005, decay: 0.1, sustain: 0.12, release: 0.03 },
    modEnvelope: { attack: 0.001, decay: 0.075, sustain: 0, release: 0.02 },
    macros: [0],
    modulation: [
      { source: "modEnv", target: "warpA", amount: 0.29 },
      { source: "macro1", target: "cutoff", amount: 0.63 },
      { source: "macro1", target: "positionA", amount: 0.44 },
      { source: "macro1", target: "warpB", amount: 0.2 },
      { source: "macro1", target: "ring", amount: 0.12 },
      { source: "macro1", target: "mix", amount: -0.09 },
    ],
    amp: { attack: 0.003, decay: 0.18, sustain: 0.85, release: 0.015 },
  });

/** Match Surge's octave. Keep a saw in tune down the middle and bring
 * up three detuned pairs around it as the vowel opens. */
export const growlSupersaw = () =>
  wavetable({
    ...articulation,
    oscA: { wave: "saw", octave: 1, phase: 0.18, level: 0.65 },
    oscB: { wave: "saw", octave: 1, unison: 6, detune: 12, spread: 0.55, phaseSpread: 0.47, level: 0.65 },
    mix: 0.38,
    filter: { cutoff: 1350, resonance: 0.12 },
    macros: [0],
    modulation: [
      onset,
      { source: "macro1", target: "mix", amount: 0.22 },
      { source: "macro1", target: "cutoff", amount: 0.76 },
    ],
  });
