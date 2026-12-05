import { wavetable } from "@oxitone/core";

/** Pure centered mono sine sub anchoring 32–90 Hz beneath the kick envelope. */
export const subBass = () =>
  wavetable({
    oscA: { level: 0 },
    oscB: { level: 0 },
    sub: { wave: "sine", octave: 0, level: 0.96 },
    voiceMode: "mono",
    amp: { attack: 0.004, decay: 0.1, sustain: 0.95, release: 0.04, releaseCurve: -0.4 },
  });

/** Folded-sine + PWM upper-bass weight translating the root cleanly on small speakers. */
export const foundationBass = () =>
  wavetable({
    oscA: {
      bank: "foldSine",
      position: 0.34,
      warpMode: "asymmetric",
      warp: 0.28,
      unison: 2,
      detune: 5,
      spread: 0.12,
    },
    oscB: { bank: "pwm", position: 0.58, octave: 1, level: 0.48 },
    mix: 0.32,
    sub: { wave: "rounded", octave: 0, level: 0.35 },
    voiceMode: "mono",
    glide: 0.02,
    filter: { cutoff: 820, resonance: 0.12 },
    filterEnvelope: { amount: 14, attack: 0.002, decay: 0.2, sustain: 0.35, release: 0.05, decayCurve: -0.45 },
    amp: { attack: 0.003, decay: 0.16, sustain: 0.88, release: 0.045 },
  });

/** FM-metallic roaring turbine growl; warp stays off so FM retains full upper-band bite. */
export const turbineBass = () =>
  wavetable({
    oscA: { bank: "fmMetallic", position: 0.32, unison: 3, detune: 8, spread: 0.34, phaseSpread: 0.3 },
    oscB: { wave: "sine", octave: 1, pitch: 12, level: 0 },
    mix: 0,
    fm: 0.38,
    ring: 0.08,
    voiceMode: "mono",
    glide: 0.025,
    filter: { cutoff: 6800, resonance: 0.14 },
    amp: { attack: 0.003, decay: 0.26, sustain: 0.78, release: 0.045, decayCurve: -0.45 },
    modEnvelope: { attack: 0.014, decay: 0.24, sustain: 0.18, release: 0.06, decayCurve: -0.45 },
    lfo2: { shape: "ramp", rateHz: (140 / 60) * 2 },
    modulation: [
      { source: "modEnv", target: "fm", amount: 0.48 },
      { source: "modEnv", target: "positionA", amount: 0.56 },
      { source: "lfo2", target: "cutoff", amount: 0.22 },
    ],
  });

/** Talking growl + vowel formant bass; FM stays off so bend-warp formants cut clearly. */
export const talkingBass = () =>
  wavetable({
    oscA: { bank: "growl", position: 0.14, warpMode: "bend", warp: 0.36, unison: 3, detune: 9, spread: 0.38 },
    oscB: { bank: "vowel", position: 0.08, octave: 1, level: 0.46 },
    mix: 0.34,
    voiceMode: "mono",
    filter: { cutoff: 7200, resonance: 0.16 },
    amp: { attack: 0.004, decay: 0.22, sustain: 0.78, release: 0.045 },
    modEnvelope: { attack: 0.085, decay: 0.18, sustain: 0.12, release: 0.045, attackCurve: -0.25 },
    modulation: [
      { source: "modEnv", target: "positionA", amount: 0.84 },
      { source: "modEnv", target: "positionB", amount: 0.78 },
      { source: "modEnv", target: "cutoff", amount: 0.26 },
    ],
  });

/** Screaming hard-sync turnaround laser stab with downward pitch + sync-warp sweep. */
export const laserBass = () =>
  wavetable({
    oscA: { bank: "hardSync", position: 0.24, warpMode: "sync", warp: 0.3, unison: 2, detune: 7, spread: 0.3 },
    oscB: { wave: "square", octave: 1, level: 0.3 },
    mix: 0.2,
    voiceMode: "mono",
    filter: { cutoff: 5800, resonance: 0.18 },
    amp: { attack: 0.002, decay: 0.16, sustain: 0.28, release: 0.035, decayCurve: -0.55 },
    modEnvelope: { attack: 0, decay: 0.18, sustain: 0, release: 0.03, decayCurve: -0.65 },
    modulation: [
      { source: "modEnv", target: "warpA", amount: 0.58 },
      { source: "modEnv", target: "positionA", amount: 0.52 },
      { source: "modEnv", target: "pitch", amount: 0.12 },
    ],
  });

/** Acid-reso + growl machine-gun turnaround bass fill for four- and eight-bar fakeouts. */
export const neuroGrowlBass = () =>
  wavetable({
    oscA: { bank: "acidReso", position: 0.28, warpMode: "asymmetric", warp: 0.4, unison: 3, detune: 11, spread: 0.36 },
    oscB: { bank: "growl", position: 0.48, octave: 0, level: 0.58 },
    mix: 0.4,
    voiceMode: "mono",
    glide: 0.015,
    filter: { cutoff: 950, resonance: 0.32 },
    filterEnvelope: { amount: 32, attack: 0.002, decay: 0.16, sustain: 0.14, release: 0.05, decayCurve: -0.6 },
    amp: { attack: 0.002, decay: 0.18, sustain: 0.55, release: 0.04, decayCurve: -0.45 },
    modEnvelope: { attack: 0, decay: 0.15, sustain: 0, release: 0.04, decayCurve: -0.55 },
    modulation: [
      { source: "modEnv", target: "warpA", amount: 0.46 },
      { source: "modEnv", target: "positionB", amount: 0.44 },
    ],
  });

/** Wide detuned analog + PWM Reese bass carrying cinematic breakdowns and Drop II weight. */
export const reeseBass = () =>
  wavetable({
    oscA: { bank: "analog", position: 0.36, unison: 7, detune: 28, spread: 0.72, phaseSpread: 0.9 },
    oscB: { bank: "pwm", position: 0.68, octave: 0, unison: 4, detune: 19, spread: 0.56, level: 0.55 },
    mix: 0.42,
    sub: { wave: "sine", octave: 0, level: 0.42 },
    voiceMode: "legato",
    glide: 0.065,
    filter: { cutoff: 920, resonance: 0.14 },
    amp: { attack: 0.02, decay: 0.35, sustain: 0.85, release: 0.16 },
    lfo: { shape: "triangle", rateHz: 140 / 60 / 8, cutoff: 7, positionA: 0.18 },
    lfo2: { shape: "sine", rateHz: 140 / 60 / 4 },
    modulation: [{ source: "lfo2", target: "positionB", amount: 0.14 }],
  });
