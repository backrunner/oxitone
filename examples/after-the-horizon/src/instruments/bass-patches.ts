import { wavetable } from "@oxitone/core";
import { hzPerBeat } from "../score/form.js";

/** One sine for both drops, with no detune. The quiet octave keeps D1 and E1 audible on small speakers. */
export const subBass = () =>
  wavetable({
    oscA: { wave: "sine", octave: 1, level: 0.2, phase: 0 },
    oscB: { level: 0 },
    mix: 0,
    sub: { wave: "sine", octave: 0, level: 1 },
    voiceMode: "mono",
    amp: { attack: 0.007, decay: 0.1, sustain: 1, release: 0.035 },
  });

/** Driven saws one octave above the sub: the root on small speakers and the grit under the chords. */
export const foundationBass = () =>
  wavetable({
    oscA: { wave: "saw", unison: 5, detune: 14, spread: 0.45, phaseSpread: 0.5 },
    oscB: { bank: "snarl", position: 0.3, level: 0.8 },
    mix: 0.36,
    voiceMode: "mono",
    filter: { cutoff: 880, resonance: 0.08 },
    filterEnvelope: { amount: 14, attack: 0.005, decay: 0.24, sustain: 0.3 },
    amp: { attack: 0.005, decay: 0.2, sustain: 0.82, release: 0.06 },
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
