import { wavetable } from "@oxitone/core";
import { hzPerBeat } from "../score/form.js";

/** The two choruses use a single sine with no detune. */
export const subBass = () =>
  wavetable({
    oscA: { level: 0 },
    oscB: { level: 0 },
    sub: { wave: "sine", octave: 0, level: 1 },
    voiceMode: "mono",
    amp: { attack: 0.006, decay: 0.1, sustain: 1, release: 0.05 },
  });

/** Drop II only. Both oscillators follow the same envelope and reset
 * together. The quiet second harmonic makes the 37–62 Hz line audible
 * higher up without adding a second oscillator at the fundamental. */
export const pressureSub = () =>
  wavetable({
    oscA: { wave: "sine", octave: 1, level: 0.24, phase: 0 },
    oscB: { level: 0 },
    mix: 0,
    sub: { wave: "sine", octave: 0, level: 1 },
    voiceMode: "mono",
    amp: { attack: 0.009, decay: 0.12, sustain: 1, release: 0.031 },
  });

/** A low-passed saw and square one octave above the sub give the root a pitch on small speakers. */
export const foundationBass = () =>
  wavetable({
    oscA: { wave: "saw", unison: 3, detune: 9, spread: 0.18, phaseSpread: 0.5 },
    oscB: { wave: "square", level: 0.7 },
    mix: 0.34,
    voiceMode: "mono",
    filter: { cutoff: 520, resonance: 0.08 },
    filterEnvelope: { amount: 14, attack: 0.005, decay: 0.24, sustain: 0.3 },
    amp: { attack: 0.005, decay: 0.2, sustain: 0.82, release: 0.06 },
  });

/**
 * "Yoi": the growl table scans upward on every note while oscillator B phase-modulates A.
 * Macro 1 offsets the scan so the score can change the vowel from note to note.
 */
export const yoiBass = () =>
  wavetable({
    oscA: { bank: "growl", position: 0.08, unison: 3, detune: 9, spread: 0.3, phaseSpread: 0.3 },
    oscB: { bank: "vowel", position: 0.4, octave: 1, level: 0.35 },
    mix: 0.22,
    fm: 0.24,
    voiceMode: "mono",
    filter: { cutoff: 3600, resonance: 0.22 },
    modEnvelope: { attack: 0.11, decay: 0.16, sustain: 0.18, release: 0.06 },
    macros: [0],
    modulation: [
      { source: "modEnv", target: "positionA", amount: 0.58 },
      { source: "modEnv", target: "cutoff", amount: 0.26 },
      { source: "modEnv", target: "fm", amount: 0.24 },
      { source: "macro1", target: "positionA", amount: 0.45 },
      { source: "macro1", target: "positionB", amount: 0.5 },
    ],
    amp: { attack: 0.004, decay: 0.2, sustain: 0.8, release: 0.045 },
  });

/** "Wub": a tempo-locked LFO opens and closes the filter on every sixteenth of the Drop I pickups. */
export const wubBass = () =>
  wavetable({
    oscA: { bank: "acidReso", position: 0.3, unison: 3, detune: 14, spread: 0.35, phaseSpread: 0.4 },
    oscB: { wave: "square", unison: 2, detune: 6, level: 0.8 },
    mix: 0.4,
    voiceMode: "mono",
    filter: { cutoff: 540, resonance: 0.19 },
    lfo: { shape: "sine", phase: 0.25, rateHz: hzPerBeat * 4, cutoff: 35, positionA: 0.28, level: 0.68 },
    amp: { attack: 0.004, decay: 0.2, sustain: 0.85, release: 0.04 },
  });

/** "Screech": a hard-sync sweep an octave up that falls back to the note. */
export const screechBass = () =>
  wavetable({
    oscA: { bank: "hardSync", position: 0.9, unison: 2, detune: 11, spread: 0.4, octave: 1 },
    oscB: { bank: "fmMetallic", position: 0.5, octave: 1, level: 0.6 },
    mix: 0.3,
    fm: 0.32,
    voiceMode: "mono",
    filter: { type: "bandpass", cutoff: 1800, resonance: 0.18 },
    modEnvelope: { attack: 0.002, decay: 0.2, sustain: 0, release: 0.05, decayCurve: -0.4 },
    modulation: [
      { source: "modEnv", target: "pitch", amount: 0.5 },
      { source: "modEnv", target: "positionA", amount: -0.7 },
      { source: "modEnv", target: "cutoff", amount: 0.5 },
    ],
    amp: { attack: 0.003, decay: 0.18, sustain: 0.6, release: 0.04 },
  });

/** Slow detuned saws that swell under the builds and the end of the break. */
export const reeseBass = () =>
  wavetable({
    oscA: { wave: "saw", unison: 3, detune: 13, spread: 0.46, phaseSpread: 0.45 },
    oscB: { wave: "triangle", level: 0.6 },
    mix: 0.3,
    voiceMode: "legato",
    glide: 0.04,
    filter: { cutoff: 460, resonance: 0.09 },
    lfo: { shape: "triangle", rateHz: hzPerBeat / 8, cutoff: 4 },
    amp: { attack: 0.075, decay: 0.25, sustain: 0.72, release: 0.19 },
  });
