import { additive, wavetable } from "@oxitone/core";

/**
 * Two fans of saws at written pitch. A holds the centre, B fills the gaps between
 * its detuned voices with a wider, offset stack. Halo owns the octave above.
 * Macro 1 bends the whole patch down for the dives at the end of a phrase.
 */
export const skyChords = () =>
  wavetable({
    oscA: { wave: "saw", unison: 7, detune: 16, spread: 0.85, phaseSpread: 0.83 },
    oscB: { wave: "saw", unison: 8, detune: 29, spread: 1, phase: 0.27, phaseSpread: 1 },
    mix: 0.46,
    noise: { level: 0.012 },
    filter: { cutoff: 15000, resonance: 0.05 },
    filterEnvelope: { amount: 9, attack: 0.004, decay: 0.55, sustain: 0.5, release: 0.2 },
    amp: { attack: 0.005, decay: 0.55, sustain: 0.93, release: 0.13 },
    macros: [0],
    modulation: [{ source: "macro1", target: "pitch", amount: -0.5 }],
  });

/** Drop-only inner voicing. Sixteen saws fan out around a tight, phase-offset centre.
 * The low-pass opens for each stroke, then rolls back under the lead. */
export const dropSupersaw = () =>
  wavetable({
    oscA: { wave: "saw", unison: 16, detune: 21, spread: 0.92, phase: 0.16, phaseSpread: 0.79 },
    oscB: { wave: "saw", unison: 3, detune: 5, spread: 0.22, phase: 0.49, phaseSpread: 0.32 },
    mix: 0.38,
    filter: { type: "lowpass", cutoff: 3300, resonance: 0.09 },
    filterEnvelope: { amount: 22, attack: 0.007, decay: 0.31, decayCurve: -0.28, sustain: 0.26, release: 0.11 },
    amp: { attack: 0.009, decay: 0.36, sustain: 0.9, release: 0.092 },
    macros: [0],
    modulation: [{ source: "macro1", target: "pitch", amount: -0.5 }],
  });

/** Thin, very wide octave layer. It carries only the upper chord tones. */
export const haloChords = () =>
  wavetable({
    oscA: { wave: "saw", unison: 7, detune: 22, spread: 1, phaseSpread: 0.91, octave: 1 },
    oscB: {
      bank: "supersawCluster",
      position: 0.35,
      unison: 5,
      detune: 11,
      spread: 0.8,
      phase: 0.41,
      phaseSpread: 1,
      octave: 1,
    },
    mix: 0.32,
    filter: { type: "highpass", cutoff: 620, resonance: 0.04 },
    amp: { attack: 0.023, decay: 0.8, sustain: 0.9, release: 0.16 },
    macros: [0],
    modulation: [{ source: "macro1", target: "pitch", amount: -0.5 }],
  });

/** Root and fifth in the centre, low-passed. Fills the octave between the bass and the chords. */
export const bodySaws = () =>
  wavetable({
    oscA: { wave: "saw", unison: 5, detune: 12, spread: 0.3, phaseSpread: 0.8 },
    oscB: { wave: "square", unison: 1, level: 0.5 },
    mix: 0.24,
    filter: { cutoff: 1500, resonance: 0.08 },
    filterEnvelope: { amount: 10, attack: 0.004, decay: 0.3, sustain: 0.35, release: 0.14 },
    amp: { attack: 0.005, decay: 0.5, sustain: 0.84, release: 0.12 },
    macros: [0],
    modulation: [{ source: "macro1", target: "pitch", amount: -0.5 }],
  });

/**
 * One-voice lead with glide. A short pitch scoop marks every re-articulated note. The detuned
 * copies are spread across the stereo field in pairs, so the line has width and a solid centre.
 */
export const horizonLead = () =>
  wavetable({
    oscA: { wave: "saw", unison: 5, detune: 13, spread: 0.6, phaseSpread: 0.7 },
    oscB: { wave: "square", unison: 3, detune: 9, spread: 0.45, octave: 1, level: 0.55 },
    mix: 0.3,
    voiceMode: "legato",
    glide: 0.055,
    filter: { cutoff: 7800, resonance: 0.05 },
    filterEnvelope: { amount: 10, attack: 0.008, decay: 0.22, sustain: 0.27, release: 0.14 },
    amp: { attack: 0.006, decay: 0.3, sustain: 0.84, release: 0.13 },
    lfo: { rateHz: 5.4, pitch: 0.09 },
    modEnvelope: { attack: 0, decay: 0.06, sustain: 0, release: 0.04 },
    modulation: [
      { source: "modEnv", target: "pitch", amount: -0.035 },
      // Harder notes open the filter by up to four semitones, so the top of a phrase is also its brightest note.
      { source: "velocity", target: "cutoff", amount: 0.085 },
    ],
  });

/** Undertow's lower lead. The pulse narrows on each strike, leaving a soft
 * octave of saws behind it. Retrigger on the grid under Horizon's legato. */
export const prismLead = () =>
  wavetable({
    oscA: { bank: "pwm", position: 0.18, unison: 5, detune: 12, spread: 0.84, phaseSpread: 0.58 },
    oscB: { wave: "saw", octave: 1, unison: 7, detune: 20, spread: 1, phaseSpread: 0.83, phase: 0.27 },
    mix: 0.37,
    voiceMode: "mono",
    filter: { cutoff: 1830, resonance: 0.08 },
    filterEnvelope: { attack: 0.012, decay: 0.21, sustain: 0.19, release: 0.05, amount: 22 },
    modEnvelope: { attack: 0.001, decay: 0.078, sustain: 0, release: 0.04 },
    modulation: [
      { source: "modEnv", target: "pitch", amount: -0.047 },
      { source: "filterEnv", target: "positionA", amount: 0.45 },
      { source: "velocity", target: "cutoff", amount: 0.09 },
    ],
    amp: { attack: 0.004, decay: 0.19, sustain: 0.69, release: 0.046 },
  });

/** Octave doubling for the final chorus, spread wide so the centre stays with the main lead. */
export const flareLead = () =>
  wavetable({
    oscA: { bank: "supersawCluster", position: 0.3, unison: 7, detune: 26, spread: 1, phaseSpread: 1, octave: 1 },
    oscB: { wave: "saw", unison: 3, detune: 11, spread: 0.6, level: 0.5 },
    mix: 0.3,
    voiceMode: "legato",
    glide: 0.055,
    filter: { type: "highpass", cutoff: 900, resonance: 0.05 },
    amp: { attack: 0.01, decay: 0.4, sustain: 0.8, release: 0.18 },
    lfo: { rateHz: 5.4, pitch: 0.09 },
  });

/** A formant peak that opens on every note gives the line a sung vowel. */
export const voxChop = () =>
  additive({
    partials: 40,
    rolloff: 0.72,
    fundamental: 0.8,
    evenOdd: 0.1,
    formant: { center: 780, width: 0.34, depth: 0.9 },
    modEnvelope: { attack: 0.09, decay: 0.24, sustain: 0.3, release: 0.12, formant: 17 },
    lfo: { rateHz: 5.2, pitch: 0.1 },
    spread: 0.35,
    voiceMode: "legato",
    glide: 0.07,
    amp: { attack: 0.012, decay: 0.3, sustain: 0.74, release: 0.16 },
  });

/** A soft triangle under a filtered octave of saws. Open slowly as the landing chord recedes. */
export const mistPad = () =>
  wavetable({
    oscA: { wave: "triangle", unison: 5, detune: 6, spread: 0.86, phaseSpread: 0.64 },
    oscB: { wave: "saw", octave: 1, unison: 3, detune: 9, spread: 1, phase: 0.32, phaseSpread: 0.58 },
    mix: 0.42,
    noise: { level: 0.018 },
    filter: { type: "lowpass", cutoff: 930, resonance: 0.06 },
    filterEnvelope: { amount: 7, attack: 1.35, decay: 1.8, sustain: 0.48, release: 1.1 },
    lfo: { shape: "sine", rateHz: 0.18, cutoff: 1.5 },
    amp: { attack: 0.94, decay: 1.4, sustain: 0.91, release: 1.28 },
  });

/** Slow, bow-like inner voices carry the chord while the saws and bass articulate the groove. */
export const innerStrings = () =>
  additive({
    partials: 18,
    rolloff: 1.04,
    fundamental: 0.92,
    evenOdd: 0.16,
    shimmer: 0.1,
    spread: 0.83,
    harmonicDecay: 0.08,
    amp: { attack: 0.24, decay: 1.1, sustain: 0.86, release: 0.37 },
  });

/**
 * The signature pulse of the intro and builds, and the arpeggio of the final chorus.
 * Velocity opens the filter, and each note takes a slightly different brightness and position,
 * so a repeated figure never plays the same note twice.
 */
export const buildPluck = () =>
  wavetable({
    oscA: { wave: "triangle", unison: 3, detune: 7, spread: 0.55, phaseSpread: 0.36 },
    oscB: { wave: "saw", level: 0.63 },
    mix: 0.37,
    filter: { cutoff: 1080, resonance: 0.12 },
    filterEnvelope: { amount: 18, attack: 0.007, decay: 0.21, sustain: 0.12, release: 0.18 },
    amp: { attack: 0.008, decay: 0.3, sustain: 0.19, release: 0.24, releaseCurve: 0.4 },
    modulation: [
      { source: "velocity", target: "cutoff", amount: 0.14 },
      { source: "noteRandom", target: "cutoff", amount: 0.03 },
      { source: "noteRandom", target: "pan", amount: 0.14 },
    ],
  });

/** Glassy bell for the answers at phrase ends. */
export const starBell = () =>
  wavetable({
    oscA: { bank: "glassBell", position: 0.35, unison: 2, detune: 5, spread: 0.7 },
    oscB: { wave: "sine", octave: 1, level: 0.5 },
    mix: 0.22,
    filter: { cutoff: 9000, resonance: 0.04 },
    modEnvelope: { attack: 0, decay: 0.5, sustain: 0, release: 0.3 },
    modulation: [{ source: "modEnv", target: "positionA", amount: 0.4 }],
    amp: { attack: 0.004, decay: 0.38, sustain: 0, release: 0.23 },
  });
