import { effect, type Project } from "@oxitone/core";
import type { createDrumMix } from "./drum-mix.js";
import { DRUM_GROUP_TRIM_DB, inputTrim } from "./gain-staging.js";

export function createBassBuses(p: Project, percussion: ReturnType<typeof createDrumMix>) {
  // A touch of harmonics lets the sine read on speakers that cannot reproduce it.
  const subBus = p.addMixerChannel({
    name: "Sub · short kick duck",
    inserts: [
      effect("saturator", { curve: 0, oversample: 1, driveDb: 5, outputDb: -3.5 }),
      effect("filter", { mode: 0, slope: 1, cutoffHz: 190, resonance: 0.707 }),
      effect("utility", { mono: 1 }),
    ],
  });
  const lowBus = p.addMixerChannel({
    name: "Bassline · harmonic foundation",
    inserts: [
      inputTrim("bassline"),
      effect("filter", { mode: 1, slope: 1, cutoffHz: 92, resonance: 0.707 }),
      effect("saturator", { curve: 1, oversample: 1, driveDb: 5, outputDb: -3 }),
      effect("stereoImager", { lowHz: 200, highHz: 1500, lowWidth: 0, midWidth: 0.8, highWidth: 1 }),
      effect("limiter", { ceilingDb: -7.8, releaseMs: 150 }),
    ],
  });
  // Growls: compress every band upward, clip, then let the kick push the whole bus down.
  // `depth` sets how much of the multiband gain change applies. The insert's dry/wet `mix` is not
  // used for that: the crossover shifts phase, so dry and wet would cancel around 180 Hz and 2.8 kHz.
  const bassBus = p.addMixerChannel({
    name: "Mid bass · kick sidechain",
    inserts: [
      effect("filter", { mode: 1, slope: 1, cutoffHz: 115, resonance: 0.707 }),
      effect("multibandDynamics", {
        depth: 0.45,
        time: 0.6,
        upwardDb: 12,
        downwardRatio: 4,
        midGainDb: 2,
        highGainDb: 6,
        outputDb: 5,
      }),
      effect("eq", {
        "band2.freqHz": 420,
        "band2.q": 1.2,
        "band2.gainDb": -2,
        "band3.freqHz": 2600,
        "band3.q": 0.8,
        "band3.gainDb": 1.5,
        "band4.freqHz": 7000,
        "band4.gainDb": 2,
      }),
      effect("clipper", { mode: 1, driveDb: 6, outputDb: -1 }),
      // Keyed from the kick bus, which leaves its clipper `DRUM_GROUP_TRIM_DB` under full scale.
      effect("compressor", { thresholdDb: -12 - DRUM_GROUP_TRIM_DB, ratio: 4, attackMs: 1, releaseMs: 70, kneeDb: 4 }),
      effect("stereoImager", { lowHz: 260, highHz: 2600, lowWidth: 0, midWidth: 1.1, highWidth: 1.35 }),
      // The kick reaches every detector on this bus, so a limiter here would hold the kick instead of
      // the growls. The maximizer has no sidechain input: with no push it is a lookahead limiter that
      // reads the bus itself.
      effect("maximizer", { thresholdDb: -3, ceilingDb: -3, character: 0, releaseMs: 80 }),
    ],
  });
  percussion.kickBus.send(bassBus, { ratio: 1, sidechain: true });
  return { subBus, lowBus, bassBus };
}

/** Integrated loudness of the master. The maximizer push below was fitted to it on the full render. */
export const MASTER_LOUDNESS_LUFS = -10;

/**
 * The mix arrives with its peaks near −6 dBFS, and every stage of the master has one job:
 * a subsonic high-pass, a tonal correction, about 1.6 dB of glue in the drops, width, then the
 * maximizer, which sets the loudness, and a limiter that guarantees the ceiling.
 *
 * Nothing in this chain clips. The drops get their density from the bus compressors, and their
 * crest comes from the body of the kick, which a clipper cannot shorten: clipping 3 dB of peaks
 * here gained 0.3 LU. The previous chain clipped 5 dB off every kick to reach the same loudness.
 */
export function configureMasterChain(p: Project) {
  p.master.inserts = [
    // Below 20 Hz there is only the DC that the saturators of the buses leave behind.
    effect("filter", { mode: 1, cutoffHz: 20, resonance: 0.707 }),
    effect("eq", { "band2.freqHz": 280, "band2.q": 0.8, "band2.gainDb": -1.5 }),
    // Glue: 2:1, slow enough that the kick and snare pass before it acts.
    effect("busCompressor", {
      thresholdDb: -20,
      ratio: 2,
      attackMs: 30,
      releaseMs: 200,
      autoRelease: 1,
      kneeDb: 6,
      sidechainHpHz: 120,
    }),
    // Mid/side width. A crossover imager here rotated the phase of kick and sub and raised the
    // peaks of the drops by 2.7 dB. The bass is already mono on its own buses.
    effect("utility", { width: 1.1 }),
    // Loudness: 12 dB of push into a −1.5 dB ceiling. The drops sit at the ceiling and the builds
    // under it, so a fast release lifts the drops more than the builds. Both processors leave
    // only 0.09 dB for peaks between samples, so the export peaks about 0.2 dB over this ceiling.
    effect("maximizer", { thresholdDb: -13.5, ceilingDb: -1.5, character: 0, releaseMs: 25 }),
    // Safety: the true peak of the export stays under −1 dBTP whatever the maximizer lets past.
    effect("limiter", { ceilingDb: -1.3, releaseMs: 50 }),
  ];
}
