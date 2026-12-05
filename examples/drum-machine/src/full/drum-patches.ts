import { noise, wavetable } from "@oxitone/core";

/** Tight mono high-mid noise click giving the kick downbeat immediate definition. */
export const kickAttack = () =>
  noise({
    color: "white",
    density: 1,
    width: 0,
    seed: 101,
    filter: { type: "bandpass", cutoff: 3400, resonance: 0.22 },
    filterEnvelope: { amount: 28, attack: 0.0005, decay: 0.014, sustain: 0, release: 0.008 },
    amp: { attack: 0.0004, decay: 0.016, sustain: 0, release: 0.008 },
    level: 1.05,
  });

/** Pitched 190 Hz fundamental body punch anchoring beat 3 of the half-time backbeat. */
export const snareBody = () =>
  wavetable({
    oscA: { wave: "sine", phase: 0 },
    oscB: { bank: "foldSine", position: 0.22, pitch: 7, level: 0.32 },
    mix: 0.18,
    noise: { level: 0.08 },
    filter: { cutoff: 2800, resonance: 0.06 },
    amp: { attack: 0.0008, decay: 0.22, sustain: 0, release: 0.055, decayCurve: -0.28 },
    modEnvelope: { attack: 0, decay: 0.024, sustain: 0, release: 0.015, decayCurve: -0.5 },
    modulation: [{ source: "modEnv", target: "pitch", amount: 0.52 }],
  });

/** Wide stereo white-noise snare wire sustain filling 1.4–12 kHz behind the crack. */
export const snareTail = () =>
  noise({
    color: "white",
    density: 1,
    width: 0.82,
    seed: 202,
    filter: { type: "highpass", cutoff: 1450, resonance: 0.18 },
    filterEnvelope: { amount: 22, attack: 0.001, decay: 0.16, sustain: 0.15, release: 0.08 },
    amp: { attack: 0.002, decay: 0.24, sustain: 0.34, release: 0.09 },
    level: 1.15,
  });

/** Stereo pink-noise clap transient for staggered pre-shifted flam strikes. */
export const snareClap = () =>
  noise({
    color: "pink",
    density: 1,
    width: 0.68,
    seed: 303,
    filter: { type: "bandpass", cutoff: 2150, resonance: 0.28 },
    amp: { attack: 0.001, decay: 0.11, sustain: 0, release: 0.06 },
    level: 1.1,
  });

/** Metallic ring-modulated ride shimmer driving second-statement drops. */
export const rideCymbal = () =>
  wavetable({
    oscA: { bank: "glassBell", position: 0.62, level: 0.24 },
    oscB: { wave: "square", pitch: 6.7, level: 0.16 },
    mix: 0.42,
    ring: 0.72,
    noise: { level: 0.55 },
    filter: { type: "highpass", cutoff: 5200, resonance: 0.05 },
    amp: { attack: 0.001, decay: 0.28, sustain: 0, release: 0.12, decayCurve: -0.25 },
  });

/** Blue-tilted stereo noise shaker articulating sixteenth-note drop groove. */
export const shaker = () =>
  noise({
    color: "blue",
    density: 1,
    width: 0.55,
    seed: 404,
    filter: { type: "highpass", cutoff: 6400, resonance: 0.18 },
    amp: { attack: 0.004, decay: 0.042, sustain: 0, release: 0.02 },
    level: 0.95,
  });

/** Synthesized sub-tom body reinforcing acoustic rock tom turnaround fills. */
export const tomFill = () =>
  wavetable({
    oscA: { wave: "sine" },
    oscB: { bank: "foldSine", position: 0.18, pitch: 7, level: 0.26 },
    mix: 0.2,
    filter: { cutoff: 1900, resonance: 0.06 },
    noise: { level: 0.04 },
    amp: { attack: 0.001, decay: 0.22, sustain: 0, release: 0.06, decayCurve: -0.3 },
    modEnvelope: { attack: 0, decay: 0.036, sustain: 0, release: 0.02, decayCurve: -0.45 },
    modulation: [{ source: "modEnv", target: "pitch", amount: 0.44 }],
  });

/** Wide metallic + white-noise crash impact marking four- and eight-bar arrivals. */
export const crashCymbal = () =>
  wavetable({
    oscA: { bank: "glassBell", position: 0.72, level: 0.16, unison: 3, detune: 18, spread: 0.9 },
    oscB: { wave: "square", pitch: 6.7, level: 0.1 },
    mix: 0.45,
    ring: 0.62,
    noise: { level: 0.88 },
    filter: { type: "highpass", cutoff: 3200, resonance: 0.04 },
    amp: { attack: 0.002, decay: 0.95, sustain: 0.08, release: 0.45, decayCurve: -0.22 },
  });

/** Curved stereo reverse noise swell pulling energy into phrase boundaries. */
export const reverseCymbal = () =>
  noise({
    color: "white",
    density: 1,
    width: 0.92,
    seed: 505,
    filter: { type: "highpass", cutoff: 2400, resonance: 0.15 },
    filterEnvelope: { amount: 30, attack: 0.36, decay: 0, sustain: 1, release: 0.015 },
    amp: { attack: 0.38, decay: 0, sustain: 1, release: 0.014 },
    level: 0.95,
  });

/** Gated supersaw tension riser accelerating across build climaxes. */
export const buildRiser = () =>
  wavetable({
    oscA: { bank: "supersawCluster", position: 0.48, unison: 5, detune: 22, spread: 0.9 },
    oscB: { bank: "pwm", position: 0.35, octave: 1, level: 0.32 },
    mix: 0.24,
    filter: { cutoff: 2200, resonance: 0.14 },
    amp: { attack: 0.06, decay: 0, sustain: 0.85, release: 0.04 },
    lfo: { shape: "ramp", rateHz: (140 / 60) * 4, level: 0.68 },
  });

/** Swept stereo white-noise riser with subtle LFO flutter and pan motion. */
export const noiseFx = () =>
  noise({
    color: "white",
    density: 1,
    width: 0.96,
    seed: 606,
    filter: { type: "bandpass", cutoff: 1200, resonance: 0.38 },
    lfo: { shape: "sine", rateHz: (140 / 60) * 2, level: 0.14, pan: 0.2 },
    amp: { attack: 0.15, decay: 0.3, sustain: 0.85, release: 0.08 },
    level: 0.95,
  });

/** Broadband stereo impact downlifter sweeping downward across section transitions. */
export const downlifter = () =>
  noise({
    color: "white",
    density: 1,
    width: 1,
    seed: 808,
    filter: { type: "lowpass", cutoff: 14000, resonance: 0.32 },
    filterEnvelope: { amount: -52, attack: 0.004, decay: 2.1, sustain: 0.04, release: 0.8 },
    amp: { attack: 0.003, decay: 2.2, sustain: 0, release: 0.85 },
    level: 1.0,
  });

/** Deep pitch-swept 808 sub impact boom anchoring major drop and breakdown arrivals. */
export const subImpactBoom = () =>
  wavetable({
    oscA: { bank: "foldSine", position: 0.16, level: 0.35 },
    sub: { level: 0.95, octave: 0, wave: "rounded" },
    mix: 0,
    voiceMode: "mono",
    filter: { type: "lowpass", cutoff: 320, resonance: 0.08 },
    modEnvelope: { attack: 0.001, decay: 0.18, sustain: 0, release: 0.12, decayCurve: -0.7 },
    modulation: [{ source: "modEnv", target: "pitch", amount: 0.62 }],
    amp: { attack: 0.003, decay: 1.45, sustain: 0, release: 0.45, decayCurve: -0.35 },
  });
