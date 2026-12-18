import { additive, effect, Pattern, Project, wavetable, whiteNoise } from "oxitone";
import { bassLine, chordBed, counterLine, drumHits, eighths, ripples } from "./parts.js";

// Glass Harbor · 24 bars in D minor. All sounds come from the built-in instruments.
const project = new Project({ name: "Glass Harbor", seed: 392 });
project.setTempo(108);
project.addMarker("First light", 0);
project.addMarker("Current", 16);
project.addMarker("Open water", 32);
project.addMarker("Still", 64);
project.addMarker("Return", 80);

const keys = project.addChannel({
  name: "Felt keys",
  level: 0.48,
  instrument: wavetable({
    oscA: { bank: "feltTine", position: 0.34, phaseSpread: 0.15 },
    oscB: { wave: "triangle", morphTo: "glass", position: 0.37, pitch: 12 },
    mix: 0.13,
    filter: { cutoff: 3400, resonance: 0.08 },
    amp: { attack: 0.008, decay: 0.31, sustain: 0.18, release: 0.25 },
  }),
  effectChain: [
    effect("eq", { "band1.freqHz": 170, "band1.gainDb": -4, "band2.gainDb": -2, "band3.gainDb": 2.5 }),
    effect("delay", { timeBeats: 0.75, feedback: 0.32, pingPong: 1, feedbackFilterHz: 4500 }, { mix: 0.2 }),
    effect("reverb", { decaySeconds: 2.4, predelayMs: 24, damping: 0.44, highpassHz: 210 }, { mix: 0.2 }),
  ],
});
const opening = new Pattern({
  name: "Refraction",
  lengthBeats: 8,
  notes: [
    { pitch: 62, start: 0, duration: 1.2, velocity: 0.72 },
    { pitch: 69, start: 0.5, duration: 0.68, velocity: 0.62 },
    { pitch: 72, start: 1, duration: 0.92, velocity: 0.77 },
    { pitch: 76, start: 1.75, duration: 0.55, velocity: 0.6 },
    { pitch: 77, start: 2.5, duration: 0.44, velocity: 0.71 },
    { pitch: 72, start: 3, duration: 0.65, velocity: 0.55 },
    { pitch: 65, start: 4, duration: 1.3, velocity: 0.74 },
    { pitch: 69, start: 4.5, duration: 0.82, velocity: 0.56 },
    { pitch: 74, start: 5, duration: 0.65, velocity: 0.8 },
    { pitch: 72, start: 5.75, duration: 0.38, velocity: 0.65 },
    { pitch: 69, start: 6.5, duration: 0.78, velocity: 0.62 },
    { pitch: 65, start: 7.25, duration: 0.5, velocity: 0.52 },
  ],
});
const answer = new Pattern({ name: "Afterglow", lengthBeats: 8, notes: counterLine });
const motif = project.addTrack("Glass motif").use(keys);
for (const bar of [1, 5, 9, 13, 21]) {
  motif.add(opening).at({ bar });
  motif.add(answer).at({ bar: bar + 2 });
}

const pad = project.addChannel({
  name: "Air choir",
  level: 0.26,
  instrument: additive({
    partials: 16, rolloff: 1.44, evenOdd: -0.16, spread: 0.64, shimmer: 0.2,
    amp: { attack: 0.34, decay: 0.9, sustain: 0.68, release: 0.72 },
  }),
  effectChain: [
    effect("chorus", { rateHz: 0.4, depth: 0.48, width: 1.34 }, { mix: 0.34 }),
    effect("reverb", { decaySeconds: 3.6, highpassHz: 200, damping: 0.36 }, { mix: 0.3 }),
  ],
});
const padTrack = project.addTrack("Tidal chords").use(pad);
const swell = new Pattern({ name: "Swell", lengthBeats: 16, notes: chordBed });
for (const bar of [1, 5, 9, 13, 17, 21]) padTrack.add(swell).at({ bar });

const bass = project.addChannel({
  name: "Velvet bass",
  level: 0.56,
  instrument: wavetable({
    oscA: { wave: "triangle", morphTo: "sine", position: 0.33 },
    filter: { cutoff: 520, resonance: 0.14 },
    amp: { attack: 0.009, decay: 0.21, sustain: 0.67, release: 0.08 },
  }),
  effectChain: [effect("tape", { driveDb: 2.5, toneHz: 4600, wow: 0.02, outputDb: -1 })],
});
const bassTrack = project.addTrack("Undercurrent").use(bass);
const low = new Pattern({ name: "Undertow", lengthBeats: 16, notes: bassLine });
for (const bar of [5, 9, 13, 21]) bassTrack.add(low).at({ bar });

const chimes = project.addChannel({
  name: "Prism",
  level: 0.29,
  pan: 0.24,
  instrument: additive({
    partials: 10, rolloff: 1.12, stretch: 0.014, harmonicDecay: 0.64, spread: 0.42,
    amp: { attack: 0.004, decay: 0.28, sustain: 0.08, release: 0.27 },
  }),
  effectChain: [effect("delay", { timeBeats: 0.375, feedback: 0.39, pingPong: 1 }, { mix: 0.26 })],
});
const chimeTrack = project.addTrack("Wind chimes").use(chimes);
const reflections = new Pattern({ name: "Scatter", lengthBeats: 8, notes: ripples });
for (const bar of [3, 7, 11, 15, 19, 23]) chimeTrack.add(reflections).at({ bar });

const kick = project.addChannel({
  name: "Sine kick",
  level: 0.82,
  instrument: wavetable({
    oscA: { wave: "sine" },
    modEnvelope: { attack: 0, decay: 0.048, sustain: 0, release: 0.02 },
    modulation: [{ source: "modEnv", target: "pitch", amount: 0.93 }],
    amp: { attack: 0.001, decay: 0.23, sustain: 0, release: 0.046 },
  }),
  effectChain: [effect("compressor", { thresholdDb: -12, ratio: 3, attackMs: 12, releaseMs: 85 })],
});
const pulse = project.addTrack("Kick").use(kick);
const downbeat = new Pattern({ name: "Pulse", lengthBeats: 8, notes: drumHits(38, [0, 2, 3.5, 4, 5.75, 6.5]) });
for (const bar of [5, 7, 9, 11, 13, 15, 21]) pulse.add(downbeat).at({ bar });

const rim = project.addChannel({
  name: "Paper snare",
  level: 0.38,
  instrument: whiteNoise({
    filter: { type: "bandpass", cutoff: 1900, resonance: 0.22 },
    amp: { attack: 0.001, decay: 0.13, sustain: 0, release: 0.05 },
  }),
  effectChain: [effect("reverb", { decaySeconds: 0.79, predelayMs: 12 }, { mix: 0.15 })],
});
const backbeat = project.addTrack("Snare").use(rim);
const snare = new Pattern({ name: "Paper", lengthBeats: 8, notes: drumHits(62, [1, 3, 5, 7]) });
for (const bar of [7, 9, 11, 13, 15, 21]) backbeat.add(snare).at({ bar });

const hats = project.addChannel({
  name: "Shaker",
  level: 0.19,
  pan: -0.2,
  instrument: whiteNoise({
    seed: 18, width: 0.44,
    filter: { type: "highpass", cutoff: 7200 },
    amp: { attack: 0.001, decay: 0.055, sustain: 0, release: 0.025 },
  }),
});
const ticks = project.addTrack("Silver dust").use(hats);
const shaker = new Pattern({ name: "Skips", lengthBeats: 8, notes: eighths });
for (const bar of [3, 5, 9, 11, 13, 15, 19, 21]) ticks.add(shaker).at({ bar });

const lead = project.addChannel({
  name: "Silk",
  level: 0.32,
  pan: -0.14,
  instrument: wavetable({
    oscA: { bank: "silkString", position: 0.53, unison: 3, detune: 7, spread: 0.52 },
    filter: { cutoff: 2200 },
    amp: { attack: 0.084, decay: 0.35, sustain: 0.55, release: 0.32 },
  }),
  effectChain: [effect("reverb", { decaySeconds: 2.7, damping: 0.4 }, { mix: 0.28 })],
});
const horizon = project.addTrack("Silk lead").use(lead);
const melody = new Pattern({
  name: "Horizon",
  lengthBeats: 16,
  notes: [
    { pitch: 81, start: 0, duration: 2.4, velocity: 0.66 },
    { pitch: 79, start: 2.5, duration: 0.7, velocity: 0.51 },
    { pitch: 77, start: 3.25, duration: 2.65, velocity: 0.75 },
    { pitch: 76, start: 6, duration: 0.7, velocity: 0.52 },
    { pitch: 74, start: 6.75, duration: 1.1, velocity: 0.63 },
    { pitch: 72, start: 8, duration: 2.95, velocity: 0.72 },
    { pitch: 76, start: 11.25, duration: 0.45, velocity: 0.46 },
    { pitch: 79, start: 12, duration: 1.5, velocity: 0.67 },
    { pitch: 74, start: 14, duration: 1.7, velocity: 0.73 },
  ],
});
for (const bar of [9, 13, 17]) horizon.add(melody).at({ bar });

export default project;
