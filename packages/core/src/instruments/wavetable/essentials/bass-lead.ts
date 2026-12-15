import type { WavetablePresetEntry } from "../preset-types.js";

export const BASS_LEAD_PRESETS: Pick<
  Record<import("../preset-types.js").WavetablePresetId, WavetablePresetEntry>,
  | "hypersawAnthem"
  | "neuroGrowlBass"
  | "reeseSubBass"
  | "acidSquelch303"
  | "hardSyncLead"
  | "metallicFmBass"
  | "westCoastFold"
  | "cyberArpSeq"
  | "subDrop808"
  | "hooverRaveLead"
> = {
  hypersawAnthem: {
    level: 0.613,
    summary: {
      id: "hypersawAnthem",
      name: "Hypersaw Anthem",
      category: "lead",
      description: "Dual 7-voice supersaw cluster stack with wide stereo detune and envelope filter shimmer.",
    },
    options: {
      oscA: { bank: "supersawCluster", position: 0.65, unison: 7, detune: 28, spread: 0.9, phaseSpread: 1 },
      oscB: { bank: "supersawCluster", position: 0.35, octave: 1, unison: 5, detune: 22, spread: 0.8, level: 0.55 },
      mix: 0.42,
      filter: { type: "lowpass", cutoff: 1400, resonance: 0.2 },
      filterEnvelope: { attack: 0.005, decay: 0.45, sustain: 0.4, release: 0.35, amount: 30, decayCurve: -0.4 },
      amp: { attack: 0.004, decay: 0.3, sustain: 0.88, release: 0.28 },
      sub: { level: 0.25, octave: -1, wave: "saw" },
    },
  },
  neuroGrowlBass: {
    level: 0.523,
    summary: {
      id: "neuroGrowlBass",
      name: "Neuro Growl Bass",
      category: "bass",
      description: "Talking formant growl bass with bend warp, LFO wavetable scan, and FM edge.",
    },
    options: {
      oscA: { bank: "growl", position: 0.2, warpMode: "bend", warp: 0.45, unison: 3, detune: 12, spread: 0.4 },
      oscB: { bank: "fmMetallic", position: 0.65, octave: 1, level: 0.35 },
      mix: 0.35,
      fm: 0.28,
      filter: { type: "bandpass", cutoff: 420, resonance: 0.45 },
      lfo: { shape: "sine", rateHz: 2.5, cutoff: 22, positionA: 0.72 },
      sub: { level: 0.65, octave: 0, wave: "sine" },
      voiceMode: "mono",
      glide: 0.05,
      amp: { attack: 0.004, decay: 0.25, sustain: 0.9, release: 0.14 },
    },
  },
  reeseSubBass: {
    level: 0.24,
    summary: {
      id: "reeseSubBass",
      name: "Reese Sub Bass",
      category: "bass",
      description: "Thick detuned dual-saw Reese with centered pure sine weight.",
    },
    options: {
      oscA: { bank: "analog", position: 0.35, unison: 7, detune: 36, spread: 0.75, phaseSpread: 1 },
      oscB: { bank: "pwm", position: 0.72, unison: 4, detune: 24, spread: 0.6 },
      mix: 0.45,
      filter: { type: "lowpass", cutoff: 520, resonance: 0.28 },
      lfo: { shape: "triangle", rateHz: 0.35, cutoff: 8, positionA: 0.25 },
      sub: { level: 0.8, octave: 0, wave: "sine" },
      voiceMode: "legato",
      glide: 0.09,
      amp: { attack: 0.012, decay: 0.2, sustain: 0.95, release: 0.2 },
    },
  },
  acidSquelch303: {
    level: 0.283,
    summary: {
      id: "acidSquelch303",
      name: "Acid Squelch 303",
      category: "bass",
      description: "Monophonic acid bassline using Acid Reso bank and resonant envelope sweep.",
    },
    options: {
      oscA: { bank: "acidReso", position: 0.25, warpMode: "asymmetric", warp: 0.35 },
      mix: 0,
      filter: { type: "lowpass", cutoff: 240, resonance: 0.78 },
      filterEnvelope: { attack: 0.002, decay: 0.22, sustain: 0.12, release: 0.14, amount: 36, decayCurve: -0.65 },
      lfo: { shape: "sine", rateHz: 0.4, positionA: 0.35 },
      voiceMode: "legato",
      glide: 0.07,
      amp: { attack: 0.002, decay: 0.28, sustain: 0.35, release: 0.12 },
    },
  },
  hardSyncLead: {
    level: 0.274,
    summary: {
      id: "hardSyncLead",
      name: "Hard Sync Lead",
      category: "lead",
      description: "Screaming oscillator sync lead driven by ModEnvelope over the Hard Sync bank.",
    },
    options: {
      oscA: { bank: "hardSync", position: 0.15, warpMode: "sync", warp: 0.3, unison: 3, detune: 14, spread: 0.5 },
      oscB: { wave: "saw", unison: 3, detune: 10, level: 0.5 },
      mix: 0.3,
      filter: { type: "lowpass", cutoff: 6500, resonance: 0.22 },
      modEnvelope: { attack: 0.003, decay: 0.38, sustain: 0.25, release: 0.2, decayCurve: -0.4 },
      modulation: [{ source: "modEnv", target: "positionA", amount: 0.8 }],
      voiceMode: "legato",
      glide: 0.06,
      amp: { attack: 0.004, decay: 0.2, sustain: 0.88, release: 0.22 },
    },
  },
  metallicFmBass: {
    level: 0.475,
    summary: {
      id: "metallicFmBass",
      name: "Metallic FM Bass",
      category: "bass",
      description: "Punchy electro metallic bass combining B->A FM and FM Metallic wavetable.",
    },
    options: {
      oscA: { bank: "fmMetallic", position: 0.28, unison: 2, detune: 9, spread: 0.35 },
      oscB: { wave: "sine", octave: 1, pitch: 7, level: 0 },
      mix: 0,
      fm: 0.55,
      ring: 0.12,
      modEnvelope: { attack: 0.002, decay: 0.28, sustain: 0.18, release: 0.15, decayCurve: -0.6 },
      modulation: [
        { source: "modEnv", target: "fm", amount: 0.42 },
        { source: "modEnv", target: "positionA", amount: 0.6 },
      ],
      filter: { type: "lowpass", cutoff: 950, resonance: 0.35 },
      filterEnvelope: { attack: 0.002, decay: 0.25, sustain: 0.2, release: 0.15, amount: 28 },
      sub: { level: 0.7, octave: 0, wave: "sine" },
      voiceMode: "mono",
      amp: { attack: 0.003, decay: 0.25, sustain: 0.75, release: 0.16 },
    },
  },
  westCoastFold: {
    level: 0.527,
    summary: {
      id: "westCoastFold",
      name: "West Coast Wavefold",
      category: "lead",
      description: "Buchla-inspired folded sine pluck modulated dynamically by envelope and velocity.",
    },
    options: {
      oscA: { bank: "foldSine", position: 0.12, unison: 2, detune: 7, spread: 0.3 },
      oscB: { wave: "triangle", octave: -1, level: 0.45 },
      mix: 0.28,
      filter: { type: "lowpass", cutoff: 3800, resonance: 0.12 },
      modEnvelope: { attack: 0.003, decay: 0.35, sustain: 0.15, release: 0.2, decayCurve: -0.5 },
      modulation: [
        { source: "modEnv", target: "positionA", amount: 0.78 },
        { source: "velocity", target: "cutoff", amount: 0.3 },
      ],
      amp: { attack: 0.003, decay: 0.55, sustain: 0.45, release: 0.28 },
    },
  },
  cyberArpSeq: {
    level: 1.032,
    summary: {
      id: "cyberArpSeq",
      name: "Cyber Arp Sequence",
      category: "arp",
      description: "Tight digital metallic arp synth tuned for fast 16th-note arpeggiators.",
    },
    options: {
      oscA: { bank: "digital", position: 0.3, warpMode: "bend", warp: 0.4, unison: 3, detune: 12 },
      oscB: { bank: "pwm", position: 0.6, octave: 1, level: 0.5 },
      mix: 0.4,
      filter: { type: "lowpass", cutoff: 520, resonance: 0.32 },
      filterEnvelope: { attack: 0.001, decay: 0.16, sustain: 0.08, release: 0.12, amount: 38, decayCurve: -0.6 },
      amp: { attack: 0.001, decay: 0.18, sustain: 0.12, release: 0.15 },
    },
  },
  subDrop808: {
    level: 0.206,
    summary: {
      id: "subDrop808",
      name: "Sub Drop 808",
      category: "bass",
      description: "Clean pitch-kicked 808 bass with gentle odd-harmonic saturation.",
    },
    options: {
      oscA: { bank: "foldSine", position: 0.15 },
      sub: { level: 0.9, octave: 0, wave: "rounded" },
      mix: 0,
      filter: { type: "lowpass", cutoff: 620, resonance: 0.08 },
      modEnvelope: { attack: 0.001, decay: 0.055, sustain: 0, release: 0.05, decayCurve: -0.75 },
      modulation: [{ source: "modEnv", target: "pitch", amount: 0.85 }],
      voiceMode: "mono",
      glide: 0.05,
      amp: { attack: 0.002, decay: 0.75, sustain: 0.4, release: 0.35 },
    },
  },
  hooverRaveLead: {
    level: 0.617,
    summary: {
      id: "hooverRaveLead",
      name: "Hoover Rave Lead",
      category: "lead",
      description: "Wide PWM & hard-sync rave stab lead with aggressive detune & sub punch.",
    },
    options: {
      oscA: { bank: "pwm", position: 0.45, unison: 8, detune: 42, spread: 0.95, phaseSpread: 1 },
      oscB: { bank: "hardSync", position: 0.42, octave: -1, unison: 6, detune: 30, spread: 0.85 },
      mix: 0.46,
      filter: { type: "lowpass", cutoff: 7200, resonance: 0.25 },
      sub: { level: 0.4, octave: -1, wave: "pulse" },
      voiceMode: "legato",
      glide: 0.06,
      amp: { attack: 0.005, decay: 0.22, sustain: 0.9, release: 0.25 },
    },
  },
};
