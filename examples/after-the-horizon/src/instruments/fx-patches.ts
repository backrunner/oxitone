import { noise, wavetable } from "@oxitone/core";

/** Ten milliseconds of band-passed noise so the kick is audible above the bass. */
export const kickClick = () =>
  noise({
    color: "white",
    width: 0,
    seed: 36,
    filter: { type: "bandpass", cutoff: 3800, resonance: 0.1 },
    amp: { attack: 0, decay: 0.012, sustain: 0, release: 0.01 },
  });

/** A quarter-second of bright noise behind every backbeat. */
export const snareAir = () =>
  noise({
    color: "white",
    width: 0.9,
    seed: 38,
    filter: { type: "bandpass", cutoff: 5200, resonance: 0.08 },
    filterEnvelope: { amount: -14, attack: 0.001, decay: 0.24, sustain: 0, release: 0.1 },
    amp: { attack: 0.001, decay: 0.27, sustain: 0, release: 0.12 },
  });

/** Band-passed noise for the builds. The score automates its cutoff and level. */
export const buildAir = () =>
  noise({
    color: "white",
    width: 0.86,
    seed: 606,
    filter: { type: "bandpass", cutoff: 900, resonance: 0.34 },
    amp: { attack: 0.3, decay: 0.3, sustain: 0.9, release: 0.03 },
  });

/** Detuned saws whose pitch and tremolo rate are driven from the timeline through macro 1. */
export const riserTone = () =>
  wavetable({
    oscA: { wave: "saw", unison: 7, detune: 34, spread: 0.9, phaseSpread: 1 },
    oscB: { wave: "square", unison: 3, detune: 18, spread: 0.6, octave: 1, level: 0.5 },
    mix: 0.3,
    filter: { cutoff: 5200, resonance: 0.12 },
    lfo: { shape: "ramp", rateHz: 2.5, level: 0.85 },
    macros: [0],
    modulation: [{ source: "macro1", target: "pitch", amount: 1 }],
    amp: { attack: 0.5, decay: 0.2, sustain: 1, release: 0.02 },
  });

/** Noise that closes downward after each drop arrival. */
export const downlifter = () =>
  noise({
    color: "pink",
    width: 0.9,
    seed: 808,
    filter: { type: "lowpass", cutoff: 1500, resonance: 0.12 },
    filterEnvelope: { amount: 40, attack: 0.004, decay: 1.7, sustain: 0, release: 0.3 },
    amp: { attack: 0.006, decay: 2.3, sustain: 0, release: 0.3 },
  });

/** A broadband crash of noise for the first downbeat of a phrase. */
export const impactNoise = () =>
  noise({
    color: "white",
    width: 1,
    seed: 101,
    filter: { type: "lowpass", cutoff: 5200, resonance: 0.05 },
    filterEnvelope: { amount: 22, attack: 0.001, decay: 0.9, sustain: 0, release: 0.4 },
    amp: { attack: 0.001, decay: 1.5, sustain: 0, release: 0.5 },
  });

/** Noise that swells toward a downbeat and stops on it. The note length sets the swell. */
export const reverseSwell = () =>
  noise({
    color: "white",
    width: 1,
    seed: 909,
    filter: { type: "highpass", cutoff: 1400, resonance: 0.1 },
    filterEnvelope: { amount: 20, attack: 0.78, decay: 0.1, sustain: 1, release: 0.02 },
    amp: { attack: 0.8, decay: 0.05, sustain: 1, release: 0.012 },
  });

/** A sine that falls an octave onto the root where the drums drop out. */
export const subFall = () =>
  wavetable({
    oscA: { level: 0 },
    oscB: { level: 0 },
    sub: { wave: "sine", octave: 0, level: 1 },
    voiceMode: "mono",
    modEnvelope: { attack: 0.001, decay: 0.55, sustain: 0, release: 0.2, decayCurve: -0.5 },
    modulation: [{ source: "modEnv", target: "pitch", amount: 0.5 }],
    amp: { attack: 0.004, decay: 1.6, sustain: 0, release: 0.25 },
  });
