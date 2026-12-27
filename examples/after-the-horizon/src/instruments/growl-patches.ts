import { wavetable } from "@oxitone/core";
import { mawTable, pistonTable, razorTable } from "./growl-tables.js";

/**
 * Every voice of the rack is played by the same three macros, written per cut in `growl-motion.ts`:
 * macro 1 scans the table (the vowel), macro 2 opens the filter and the FM, macro 3 bends the pitch
 * an octave either way around its centre.
 */
const BEND = { source: "macro3", target: "pitch", amount: 1 } as const;
const macros = [0, 0, 0.5];
const cut = { attack: 0.0015, decay: 0.09, sustain: 0.94, release: 0.014 };

/** The mouth: one resampled growl in the centre and a detuned pair of saws that fills its gaps. */
export const mawGrowl = () =>
  wavetable({
    oversampling: 2,
    voiceMode: "mono",
    oscA: { frames: mawTable(), octave: -1, level: 1 },
    oscB: { wave: "sine", octave: 0, level: 0 },
    oscC: { bank: "snarl", octave: -1, unison: 4, detune: 13, spread: 0.7, phaseSpread: 0.4, level: 0.34 },
    fm: 0.05,
    mix: 0,
    macros,
    filter: { cutoff: 900, resonance: 0.16 },
    modEnvelope: { attack: 0.001, decay: 0.05, sustain: 0, release: 0.02 },
    modulation: [
      BEND,
      { source: "macro1", target: "positionA", amount: 1 },
      { source: "macro1", target: "positionC", amount: 0.8 },
      { source: "macro2", target: "cutoff", amount: 0.92 },
      { source: "macro2", target: "fm", amount: 0.16 },
      { source: "modEnv", target: "pitch", amount: 0.22 },
    ],
    amp: cut,
  });

/** The scream, an octave above the mouth. */
export const razorLead = () =>
  wavetable({
    oversampling: 2,
    voiceMode: "mono",
    glide: 0.03,
    oscA: { frames: razorTable(), unison: 3, detune: 9, spread: 0.5, phaseSpread: 0.3 },
    oscB: { bank: "laserSync", octave: 0, unison: 2, detune: 14, spread: 0.8, level: 0.7 },
    mix: 0.3,
    fm: 0.08,
    macros,
    filter: { cutoff: 2300, resonance: 0.22 },
    lfo: { shape: "sine", rateHz: 7.1, pitch: 0.16 },
    modEnvelope: { attack: 0.001, decay: 0.07, sustain: 0, release: 0.03 },
    modulation: [
      BEND,
      { source: "macro1", target: "positionA", amount: 1 },
      { source: "macro1", target: "positionB", amount: 0.7 },
      { source: "macro2", target: "cutoff", amount: 0.62 },
      { source: "macro2", target: "fm", amount: 0.2 },
      { source: "modEnv", target: "pitch", amount: -0.3 },
    ],
    amp: cut,
  });

/** A tearing wall of saws. Macro 1 grinds one saw against the next by audio-rate FM. */
export const chainsawBass = () =>
  wavetable({
    oversampling: 2,
    voiceMode: "mono",
    oscA: { wave: "saw", octave: -1, unison: 7, detune: 24, spread: 0.9, phaseSpread: 0.9 },
    oscB: { wave: "saw", octave: 0, unison: 5, detune: 17, spread: 0.7, phaseSpread: 0.7, level: 0.8 },
    mix: 0.42,
    macros,
    filter: { cutoff: 1400, resonance: 0.12 },
    modulation: [
      BEND,
      { source: "macro1", target: "fm", amount: 0.5 },
      { source: "macro1", target: "warpA", amount: 0.6 },
      { source: "macro2", target: "cutoff", amount: 0.78 },
    ],
    amp: cut,
  });

/** A struck pipe: the table closes and the pitch snaps down within a sixteenth. */
export const pistonStab = () =>
  wavetable({
    oversampling: 2,
    voiceMode: "mono",
    oscA: { frames: pistonTable(), octave: -1, unison: 2, detune: 7, spread: 0.4 },
    oscB: { bank: "ironComb", octave: 0, level: 0.8 },
    mix: 0.32,
    macros,
    filter: { cutoff: 5200, resonance: 0.1 },
    modEnvelope: { attack: 0.0005, decay: 0.085, sustain: 0, release: 0.02, decayCurve: -0.5 },
    modulation: [
      BEND,
      { source: "modEnv", target: "pitch", amount: 0.5 },
      { source: "ampEnv", target: "positionA", amount: -0.7 },
      { source: "macro1", target: "positionA", amount: 1 },
      { source: "macro1", target: "positionB", amount: 0.6 },
      { source: "macro2", target: "cutoff", amount: 0.4 },
    ],
    amp: { attack: 0.0005, decay: 0.2, sustain: 0.34, release: 0.02, decayCurve: -0.35 },
  });

/** Pulse arpeggio of the cut-up bars: two narrow pulses and a detuned saw pair, plucked hard. */
export const chipPulse = () =>
  wavetable({
    oversampling: 2,
    voiceMode: "mono",
    oscA: { wave: "square", octave: -1, unison: 2, detune: 8, spread: 0.6 },
    oscB: { bank: "pwm", position: 0.6, octave: 0, unison: 2, detune: 12, spread: 0.9 },
    oscC: { wave: "saw", octave: -1, unison: 4, detune: 18, spread: 1, phaseSpread: 0.6, level: 0.6 },
    mix: 0.42,
    macros,
    filter: { cutoff: 3400, resonance: 0.14 },
    filterEnvelope: { amount: 26, attack: 0.001, decay: 0.07, sustain: 0.2, release: 0.02 },
    modulation: [BEND, { source: "macro1", target: "positionB", amount: 0.4 }],
    amp: { attack: 0.001, decay: 0.09, sustain: 0.6, release: 0.016 },
  });
