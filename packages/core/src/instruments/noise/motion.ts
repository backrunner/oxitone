/** Sustained atmospheres and short transitions. All motion runs in the instrument. */
export const motionPresets = {
  openAir: {
    summary: {
      id: "openAir",
      name: "Open Air",
      category: "texture",
      description: "A wide, airy white veil with the low midrange carved away.",
    },
    options: {
      color: "white",
      seed: 317,
      width: 0.96,
      filter: { type: "lowpass", cutoff: 7200, resonance: 0.05, lowCutHz: 1550 },
      drift: { rateHz: 0.34, cutoff: 8, level: 0.28, pan: 0.21 },
      amp: { attack: 1.6, sustain: 1, release: 2.7 },
      level: 0.24,
    },
  },
  distantWind: {
    summary: {
      id: "distantWind",
      name: "Distant Wind",
      category: "texture",
      description: "Low pink gusts through a drifting resonant band, with a long fade to silence.",
    },
    options: {
      color: "pink",
      seed: 631,
      width: 0.77,
      filter: { type: "bandpass", cutoff: 540, resonance: 0.46, lowCutHz: 95 },
      drift: { rateHz: 0.31, cutoff: 17, level: 0.48, pan: 0.52 },
      lfo: { rateHz: 0.11, cutoff: 5, level: 0.18 },
      amp: { attack: 1.1, sustain: 1, release: 3.4 },
      level: 1.72,
    },
  },
  shoreBreak: {
    summary: {
      id: "shoreBreak",
      name: "Shore Break",
      category: "texture",
      description: "Broad swells of surf with a shifting crest and soft undertow.",
    },
    options: {
      color: "pink",
      seed: 176,
      width: 0.88,
      filter: { type: "lowpass", cutoff: 2100, resonance: 0.11, lowCutHz: 115 },
      lfo: { rateHz: 0.16, phase: 0.75, cutoff: 15, level: 0.52 },
      drift: { rateHz: 0.56, cutoff: 8, level: 0.21, pan: 0.28 },
      amp: { attack: 1.8, sustain: 1, release: 2.4 },
      level: 0.59,
    },
  },
  nightRain: {
    summary: {
      id: "nightRain",
      name: "Night Rain",
      category: "texture",
      description: "Fine stereo drops with a softly shifting, band-limited patter.",
    },
    options: {
      color: "crackle",
      density: 0.8,
      width: 1,
      seed: 1024,
      filter: { type: "lowpass", cutoff: 4250, resonance: 0.19, lowCutHz: 720 },
      drift: { rateHz: 0.57, cutoff: 6, level: 0.28, pan: 0.14 },
      amp: { attack: 0.8, sustain: 1, release: 1.7 },
      level: 0.68,
    },
  },
  reverseBreath: {
    summary: {
      id: "reverseBreath",
      name: "Reverse Breath",
      category: "fx",
      description: "A two-beat inhale opening from a narrow hiss to a full white burst.",
    },
    options: {
      color: "white",
      width: 0.83,
      filter: { type: "highpass", cutoff: 15400, resonance: 0.06, lowCutHz: 180 },
      sweep: { beats: 2, toHz: 480, curve: 0.56, fade: 1 },
      amp: { attack: 0.002, sustain: 1, release: 0.035 },
      level: 0.31,
    },
  },
  jetPass: {
    summary: {
      id: "jetPass",
      name: "Jet Pass",
      category: "fx",
      description: "A focused, falling four-beat whistle with a wide stereo tail.",
    },
    options: {
      color: "pink",
      width: 0.91,
      filter: { type: "bandpass", cutoff: 9800, resonance: 0.45, lowCutHz: 110 },
      sweep: { beats: 4, toHz: 240, curve: -0.17, fade: -0.76 },
      amp: { attack: 0.055, sustain: 1, release: 0.48 },
      level: 1.95,
    },
    level: 0.98,
  },
} as const;
