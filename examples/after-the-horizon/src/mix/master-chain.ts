import { effect, type Project } from "@oxitone/core";
import { form } from "../score/form.js";
import { automation } from "../shared.js";
import type { createDrumMix } from "./drum-mix.js";
import { DRUM_GROUP_TRIM_DB, inputTrim } from "./gain-staging.js";

export function createBassBuses(p: Project, percussion: ReturnType<typeof createDrumMix>) {
  // A touch of harmonics lets the sine read on speakers that cannot reproduce it.
  const subBus = p.addMixerChannel({
    name: "Sub · short kick duck",
    inserts: [
      effect("saturator", { curve: 0, oversample: 1, driveDb: 5, outputDb: -3.5 }),
      effect("filter", { mode: 0, slope: 1, cutoffHz: 190, resonance: 0.707 }),
      // During the drops, let the actual kick body control the sine's return.
      effect(
        "compressor",
        {
          thresholdDb: -13 - DRUM_GROUP_TRIM_DB,
          ratio: 4,
          attackMs: 0.9,
          releaseMs: 42,
          kneeDb: 4,
          sidechainHighpassHz: 40,
        },
        { mix: 0 },
      ),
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
  // Every voice arrives squashed and clipped with its lows already in the centre. The bus joins them,
  // lets the kick through and holds the peaks.
  const rackBus = p.addMixerChannel({
    name: "Growl rack · kick sidechain",
    inserts: [
      // Upward compression lifts the middle of every voice. Give the chest back and ease the honk.
      effect("eq", {
        "band1.freqHz": 175,
        "band1.gainDb": 4.5,
        "band2.freqHz": 1050,
        "band2.q": 0.6,
        "band2.gainDb": -4,
        "band4.freqHz": 6500,
        "band4.gainDb": 2,
      }),
      effect("clipper", { mode: 1, driveDb: RACK_DRIVE_DB, outputDb: 0 }),
      effect("compressor", {
        thresholdDb: -12 - DRUM_GROUP_TRIM_DB,
        ratio: 4,
        attackMs: 1,
        releaseMs: 45,
        kneeDb: 4,
        sidechainHighpassHz: 65,
      }),
      // The kick reaches every detector on this bus, so a limiter here would hold the kick instead of the
      // growls. The maximizer has no sidechain input and reads the bus itself.
      effect("maximizer", { thresholdDb: -3, ceilingDb: -0.5, character: 0, releaseMs: 80 }),
    ],
  });
  // A wall of growls at full level leaves the snare nothing to rise above.
  rackBus.level = 0.75;
  // The key is post-fader. The thresholds account for the kick's group trim.
  for (const bus of [subBus, rackBus]) percussion.kickBus.send(bus, { ratio: 1, sidechain: true });
  return { subBus, lowBus, rackBus };
}

/** Shared drive after the individually clipped cuts. */
export const RACK_DRIVE_DB = 8;

/** Integrated loudness of the master. The maximizer push below was fitted to it on the full render. */
export const MASTER_LOUDNESS_LUFS = -9.9;

/** Push into the master clipper. Fitted to `MASTER_LOUDNESS_LUFS` on the full render. */
const MASTER_DRIVE_DB = 6;

/**
 * Level of the song into the clipper, in decibels. Each build backs away from the ceiling while it
 * gets busier, so the drop arrives louder and not only denser.
 */
const MASTER_RIDE: readonly (readonly [bar: number, gainDb: number])[] = [
  [0, 0],
  [form.buildI + 8, 0],
  [form.dropI - 0.3, -2.5],
  [form.dropI, 0],
  [form.buildII + 8, 0],
  [form.dropII - 0.3, -2.5],
  [form.dropII, 0],
];

/** Leave kick and snare attacks intact through the glue compressor. */
export function configureMasterChain(p: Project) {
  p.master.inserts = [
    // Remove DC and subsonic content before the band detectors.
    effect("filter", { mode: 1, cutoffHz: 20, resonance: 0.707 }),
    // The piano and Mist usually sit below the 280 Hz threshold. Dig deeper when the
    // saws and bass stack up, and let the outer bands catch sustained extremes.
    effect("dynamicEq", {
      "band1.freqHz": 76,
      "band1.thresholdDb": -24,
      "band1.dynDb": -1.5,
      "band2.freqHz": 280,
      "band2.q": 0.87,
      "band2.gainDb": -0.55,
      "band2.thresholdDb": -27.5,
      "band2.dynDb": -2.7,
      "band3.freqHz": 3100,
      "band3.q": 1.27,
      "band3.thresholdDb": -25,
      "band3.dynDb": -1.8,
      "band4.freqHz": 9500,
      "band4.gainDb": 0.42,
      "band4.thresholdDb": -29,
      "band4.dynDb": -1.3,
      attackMs: 28,
      releaseMs: 150,
    }),
    // Tame exposed upper harmonics without filling the gaps between piano notes.
    effect("spectralBalancer", {
      mode: 0,
      profile: 1,
      amount: 0.15,
      crestDb: 4.5,
      speed: 0.32,
      focusLowHz: 600,
      focusHighHz: 12500,
    }),
    // Keep some dry attack and reduce the sub's influence on the linked detector.
    effect("busCompressor", {
      thresholdDb: -20.5,
      ratio: 1.8,
      attackMs: 55,
      releaseMs: 200,
      autoRelease: 1,
      kneeDb: 6,
      sidechainHpHz: 115,
      stereoLink: 1,
      parallelMix: 0.7,
    }),
    // Mid/side width. A crossover imager here rotated the phase of kick and sub and raised the
    // peaks of the drops by 2.7 dB. The bass is already mono on its own buses.
    effect("utility", { width: 1.1 }),
    // Round the peaks of kick, snare and growls together. The clipper reacts within a sample and
    // recovers at once, so the sustained bass does not pump the way a limiter this deep would make it.
    effect("clipper", { mode: 1, driveDb: MASTER_DRIVE_DB, outputDb: 3.5 }),
    // Longer recovery avoids chasing the low sine on every half cycle.
    effect("maximizer", { thresholdDb: -3, ceilingDb: -1.2, character: 0, releaseMs: 60, stereoLink: 1 }),
    // Catch remaining overshoots. Verify reconstructed peak on the finished PCM.
    effect("limiter", { ceilingDb: -1, releaseMs: 50 }),
  ];
  // Utility gain maps −24…24 dB linearly.
  const ride = p.master.inserts.findIndex((fx) => fx.pluginId === "oxitone.utility");
  p.master.automate(
    `insert.${ride}.parameter.gainDb`,
    automation.polyline(MASTER_RIDE.map(([bar, gainDb]) => ({ beat: bar * 4, value: (24 + gainDb) / 48 }))),
  );
}
