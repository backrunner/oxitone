import { effect } from "../../../channels/effects.js";
import { collection, echo, ensemble, pressure, space } from "../patch.js";

const sound = collection("house");

export const HOUSE = {
  terraceStab: sound("terraceStab", {
    name: "Terrace Stab",
    category: "keys",
    description: "Play one note for a minor seventh shell. The fifth and seventh bloom through their own filter.",
    level: 1.57,
    knobs: [
      ["Open", "cutoff", 0.43],
      ["Seventh", "levelC", 0.24],
      ["Air", "cutoff2", 0.31],
      ["Focus", "resonance", 0.22],
    ],
    synth: {
      oscA: { bank: "analog", position: 0.74 },
      oscB: { wave: "saw", pitch: 7.035 },
      oscC: { bank: "pwm", position: 0.21, pitch: 10, level: 0.38 },
      mix: 0.44,
      filter: { cutoff: 610, resonance: 0.13 },
      filterEnvelope: { attack: 0.004, decay: 0.19, sustain: 0.06, amount: 26 },
      filter2: { routing: "split", type: "lowpass", cutoff: 1130, resonance: 0.11, mix: 0.51 },
      amp: { attack: 0.005, decay: 0.34, sustain: 0.16, release: 0.14 },
      modulation: [
        { source: "filterEnv", target: "cutoff2", amount: 0.43 },
        { source: "velocity", target: "cutoff", amount: 0.17 },
      ],
    },
    effects: () => [pressure(4), ensemble(0.58, 0.23), echo(0.375, 0.17, 0.25), space(1.4, 0.16)],
  }),
  garageOrgan: sound("garageOrgan", {
    name: "Garage Organ",
    category: "organ",
    description: "A quick percussion drawbar over a sustained hollow body. Play offbeat bass or short chords.",
    level: 0.24,
    knobs: [
      ["Stops", "positionA", 0.48],
      ["Percussion", "levelC", 0.17],
      ["Bark", "mix", 0.38],
      ["Brightness", "cutoff", 0.32],
    ],
    synth: {
      oscA: { bank: "organDrawbar", position: 0.36 },
      oscB: { wave: "square", octave: 1 },
      mix: 0.095,
      oscC: { wave: "sine", pitch: 19.02, level: 0.026 },
      filter: { cutoff: 1780 },
      amp: { attack: 0.002, decay: 0.22, sustain: 0.67, release: 0.062 },
      modEnvelope: { attack: 0.001, decay: 0.089, sustain: 0 },
      modulation: [
        { source: "modEnv", target: "levelC", amount: 0.46 },
        { source: "modEnv", target: "noiseLevel", amount: 0.024 },
        { source: "velocity", target: "cutoff", amount: 0.23 },
      ],
    },
    effects: () => [pressure(3.5), ensemble(2.25, 0.14), space(0.91, 0.09)],
  }),
  rubberBounce: sound("rubberBounce", {
    name: "Rubber Bounce",
    category: "bass",
    description: "Short elastic pluck. The mod envelope brings in the FM overtone before the bass settles.",
    level: 0.49,
    knobs: [
      ["Knock", "fm", 0.19],
      ["Snap", "cutoff", 0.52],
      ["Spring", "resonance", 0.2],
      ["Round", "subLevel", 0.22],
    ],
    synth: {
      voiceMode: "mono",
      glide: 0.021,
      oversampling: 2,
      oscA: { wave: "sine", morphTo: "saw", position: 0.42 },
      oscB: { wave: "sine", octave: 1, level: 0 },
      fm: 0.07,
      sub: { wave: "rounded", octave: 0, level: 0.18 },
      filter: { cutoff: 340, resonance: 0.18 },
      filterEnvelope: { attack: 0.002, decay: 0.142, sustain: 0, amount: 29, decayCurve: -0.51 },
      amp: { attack: 0.003, decay: 0.3, sustain: 0.27, release: 0.064 },
      modEnvelope: { attack: 0.001, decay: 0.079, sustain: 0, decayCurve: -0.56 },
      modulation: [
        { source: "modEnv", target: "fm", amount: 0.33 },
        { source: "modEnv", target: "pitch", amount: 0.08 },
      ],
    },
    effects: () => [effect("saturator", { oversample: 1, curve: 0, driveDb: 4, outputDb: -2.8 })],
  }),
  balconyPluck: sound("balconyPluck", {
    name: "Balcony Pluck",
    category: "pluck",
    description: "A muted stereo pluck with a glass octave and a dotted echo for a second rhythm.",
    level: 1.1,
    knobs: [
      ["Glow", "cutoff", 0.46],
      ["Glass", "mix", 0.28],
      ["Pulse", "positionA", 0.39],
      ["Resonance", "resonance", 0.19],
    ],
    synth: {
      oscA: { bank: "pwm", position: 0.29, unison: 3, detune: 11, spread: 0.56, phaseSpread: 0.32 },
      oscB: { bank: "glassBell", octave: 1, position: 0.14 },
      mix: 0.21,
      filter: { cutoff: 720, resonance: 0.092 },
      filterEnvelope: { attack: 0.005, decay: 0.28, sustain: 0.13, amount: 33 },
      amp: { attack: 0.004, decay: 0.34, sustain: 0.13, release: 0.175 },
      modulation: [
        { source: "velocity", target: "cutoff", amount: 0.16 },
        { source: "noteRandom", target: "pan", amount: 0.18 },
      ],
    },
    effects: () => [echo(0.75, 0.24), space(1.82, 0.17)],
  }),
};
