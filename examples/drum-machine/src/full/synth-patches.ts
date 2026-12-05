import { additive, wavetable } from "@oxitone/core";

/** Hero anthem lead: supersawCluster + octave hardSync bite with expressive vibrato. */
export const horizonLead = () =>
  wavetable({
    oscA: { bank: "supersawCluster", position: 0.54, unison: 5, detune: 14, spread: 0.42, phaseSpread: 0.55 },
    oscB: { bank: "hardSync", position: 0.26, octave: 1, unison: 3, detune: 8, spread: 0.32, level: 0.5 },
    mix: 0.32,
    filter: { cutoff: 8200, resonance: 0.08 },
    filterEnvelope: { amount: 11, attack: 0.002, decay: 0.22, sustain: 0.24, release: 0.18, decayCurve: -0.5 },
    amp: { attack: 0.004, decay: 0.18, sustain: 0.88, release: 0.14, releaseCurve: -0.4 },
    lfo: { rateHz: 5.4, pitch: 0.045, positionA: 0.05 },
    modEnvelope: { attack: 0, decay: 0.18, sustain: 0, release: 0.09, decayCurve: -0.45 },
    modulation: [
      { source: "modEnv", target: "positionB", amount: 0.34 },
      { source: "velocity", target: "cutoff", amount: 0.12 },
    ],
  });

/** 28-partial vocal/reed harmonic lead cutting cleanly through dense supersaw mids. */
export const vocalReedLead = () =>
  additive({
    partials: 28,
    rolloff: 0.68,
    evenOdd: -0.58,
    fundamental: 1.15,
    formant: { center: 1780, width: 0.42, depth: 0.72 },
    modEnvelope: { attack: 0.006, decay: 0.24, sustain: 0.35, release: 0.16, formant: 18, rolloff: -0.32 },
    lfo: { shape: "sine", rateHz: 5.3, pitch: 0.08, formant: 6 },
    voiceMode: "legato",
    glide: 0.035,
    spread: 0.32,
    amp: { attack: 0.006, decay: 0.18, sustain: 0.9, release: 0.16 },
  });

/** Folded-sine + glass-bell upper-octave transient shimmer articulating hook attacks. */
export const octaveGlassLead = () =>
  wavetable({
    oscA: { bank: "foldSine", position: 0.22, unison: 3, detune: 8, spread: 0.58, phaseSpread: 0.4 },
    oscB: { bank: "glassBell", position: 0.46, octave: 1, unison: 2, detune: 6, spread: 0.5, level: 0.52 },
    mix: 0.35,
    fm: 0.14,
    filter: { cutoff: 9600, resonance: 0.06 },
    filterEnvelope: { amount: 16, attack: 0.001, decay: 0.25, sustain: 0.12, release: 0.18, decayCurve: -0.55 },
    amp: { attack: 0.002, decay: 0.34, sustain: 0.42, release: 0.2, decayCurve: -0.45 },
    modEnvelope: { attack: 0, decay: 0.16, sustain: 0, release: 0.1 },
    modulation: [{ source: "modEnv", target: "positionA", amount: 0.48 }],
  });

/** Glistening glass-bell countermelody answering the hook in Drop II. */
export const tapeGlass = () =>
  wavetable({
    oscA: { bank: "glassBell", position: 0.38, unison: 4, detune: 9, spread: 0.74, phaseSpread: 0.52 },
    oscB: { wave: "glass", octave: 1, level: 0.46 },
    mix: 0.28,
    fm: 0.15,
    filter: { cutoff: 7400, resonance: 0.08 },
    filterEnvelope: { amount: 18, attack: 0.001, decay: 0.45, sustain: 0.12, release: 0.35 },
    amp: { attack: 0.002, decay: 0.48, sustain: 0.14, release: 0.32, decayCurve: -0.5 },
    lfo: { rateHz: 0.48, positionA: 0.14, pitch: 0.025 },
  });

/** Tight digital/PWM arp synth tuned for accelerating sixteenth-note build and drop sparkles. */
export const crystalKeys = () =>
  wavetable({
    oscA: { bank: "digital", position: 0.28, warpMode: "bend", warp: 0.32, unison: 3, detune: 10, spread: 0.68 },
    oscB: { bank: "pwm", position: 0.56, octave: 1, level: 0.44 },
    mix: 0.34,
    filter: { cutoff: 820, resonance: 0.2 },
    filterEnvelope: { amount: 36, attack: 0.001, decay: 0.2, sustain: 0.06, release: 0.14, decayCurve: -0.62 },
    amp: { attack: 0.002, decay: 0.26, sustain: 0.08, release: 0.18, decayCurve: -0.52 },
    modulation: [{ source: "velocity", target: "cutoff", amount: 0.18 }],
  });

/** Snappy PWM + glass-bell chord pluck answering between supersaw phrases. */
export const chordPluck = () =>
  wavetable({
    oscA: { bank: "pwm", position: 0.24, unison: 5, detune: 13, spread: 0.65, phaseSpread: 0.55 },
    oscB: { bank: "glassBell", position: 0.52, octave: 1, unison: 3, detune: 9, spread: 0.58, level: 0.42 },
    mix: 0.34,
    filter: { cutoff: 460, resonance: 0.18 },
    filterEnvelope: { amount: 38, attack: 0.001, decay: 0.22, sustain: 0.04, release: 0.14, decayCurve: -0.68 },
    amp: { attack: 0.002, decay: 0.26, sustain: 0.03, release: 0.14, decayCurve: -0.6 },
    modulation: [{ source: "velocity", target: "cutoff", amount: 0.16 }],
  });
