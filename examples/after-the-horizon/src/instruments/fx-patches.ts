import { noise, wavetable } from "@oxitone/core";

/** Twelve milliseconds of band-passed noise so the kick is audible above the bass. */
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

/** A reverse glass chord. The upper partials emerge just before the downbeat,
 * then close quickly while the fundamental fades into the room. */
export const bowedGlass = () =>
  wavetable({
    oscA: { bank: "glassBell", position: 0.1, unison: 5, detune: 13, spread: 0.95, phaseSpread: 0.76 },
    oscB: { wave: "triangle", octave: 1, unison: 3, detune: 8, spread: 0.85, phaseSpread: 0.35 },
    mix: 0.24,
    filter: { cutoff: 1420, resonance: 0.06 },
    filterEnvelope: { amount: 29, attack: 0.76, decay: 0.23, sustain: 0.16, release: 0.32 },
    modEnvelope: { attack: 0.71, decay: 0.32, sustain: 0.15, release: 0.32 },
    modulation: [{ source: "modEnv", target: "positionA", amount: 0.38 }],
    amp: { attack: 0.77, attackCurve: 0.48, decay: 0.22, sustain: 0.5, release: 0.86 },
  });

/** Band-passed noise for the builds. The score automates its cutoff and level. */
export const buildAir = () =>
  noise({
    color: "white",
    width: 0.86,
    seed: 606,
    filter: { type: "bandpass", cutoff: 900, resonance: 0.19 },
    lfo: { shape: "sine", rateHz: 5, cutoff: 2.2, level: 0.14, pan: 0.12 },
    amp: { attack: 0.3, decay: 0.3, sustain: 0.9, release: 0.03 },
  });

/** Detuned saws whose pitch and tremolo rate are driven from the timeline through macro 1. */
export const riserTone = () =>
  wavetable({
    oscA: { wave: "saw", unison: 7, detune: 23, spread: 0.9, phaseSpread: 1 },
    oscB: { wave: "square", unison: 3, detune: 18, spread: 0.6, octave: 1, level: 0.5 },
    mix: 0.19,
    filter: { cutoff: 1800, resonance: 0.07 },
    lfo: { shape: "sine", phase: 0.25, rateHz: 2.5, level: 0.62 },
    macros: [0],
    modulation: [
      { source: "macro1", target: "pitch", amount: 1 },
      { source: "macro1", target: "cutoff", amount: 0.86 },
    ],
    amp: { attack: 0.5, decay: 0.2, sustain: 1, release: 0.02 },
  });

/** Noise that closes downward after each drop arrival. */
export const downlifter = () =>
  noise({
    color: "pink",
    width: 0.9,
    seed: 808,
    filter: { type: "lowpass", cutoff: 820, resonance: 0.07 },
    filterEnvelope: { amount: 44, attack: 0.025, decay: 1.95, sustain: 0, release: 0.3 },
    lfo: { shape: "sine", rateHz: 0.625, pan: 0.23, level: 0.16 },
    amp: { attack: 0.026, decay: 2.35, sustain: 0, release: 0.3 },
  });

/** A short, darkening burst just behind the recorded crash and kick. */
export const impactNoise = () =>
  noise({
    color: "white",
    width: 1,
    seed: 101,
    filter: { type: "lowpass", cutoff: 1800, resonance: 0.08 },
    filterEnvelope: { amount: 31, attack: 0.012, decay: 0.53, sustain: 0, release: 0.4 },
    amp: { attack: 0.012, decay: 0.93, sustain: 0, release: 0.28 },
  });

/** Noise that swells toward a downbeat and stops on it. The note length sets the swell. */
export const reverseSwell = () =>
  noise({
    color: "white",
    width: 1,
    seed: 909,
    filter: { type: "bandpass", cutoff: 850, resonance: 0.16 },
    filterEnvelope: { amount: 37, attack: 0.78, decay: 0.1, sustain: 1, release: 0.02 },
    amp: { attack: 0.8, decay: 0.05, sustain: 1, release: 0.045 },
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
