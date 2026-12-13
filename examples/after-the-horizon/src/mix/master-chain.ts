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
  // Growls: compress every band upward, clip, then let the kick push the whole bus down.
  // `depth` sets how much of the multiband gain change applies. The insert's dry/wet `mix` is not
  // used for that: the crossover shifts phase, so dry and wet would cancel around 180 Hz and 2.8 kHz.
  const bassBus = p.addMixerChannel({
    name: "Mid bass · kick sidechain",
    inserts: [
      inputTrim("growl"),
      effect("filter", { mode: 1, slope: 1, cutoffHz: 84, resonance: 0.707 }),
      effect("multibandDynamics", {
        depth: 0.34,
        time: 0.6,
        upwardDb: 9,
        downwardRatio: 3,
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
      effect("clipper", { mode: 1, driveDb: 4, outputDb: 0 }),
      // Weight the attack over the kick's low tail. Let the next sixteenth speak.
      effect("compressor", {
        thresholdDb: -12 - DRUM_GROUP_TRIM_DB,
        ratio: 4,
        attackMs: 1,
        releaseMs: 45,
        kneeDb: 4,
        sidechainHighpassHz: 65,
      }),
      effect("stereoImager", { lowHz: 260, highHz: 2600, lowWidth: 0, midWidth: 1.1, highWidth: 1.35 }),
      // The kick reaches every detector on this bus, so a limiter here would hold the kick instead of
      // the growls. The maximizer has no sidechain input: with no push it is a lookahead limiter that
      // reads the bus itself.
      effect("maximizer", { thresholdDb: -3, ceilingDb: -3, character: 0, releaseMs: 80 }),
    ],
  });
  // Talk arrives filtered and clipped with its lows already in the centre.
  // A crossover here would shift the phase and rebuild those peaks.
  const rackBus = p.addMixerChannel({
    name: "Growl rack · kick sidechain",
    inserts: [
      effect("clipper", { mode: 1, driveDb: RACK_DRIVE_DB, outputDb: 0 }),
      effect("compressor", {
        thresholdDb: -12 - DRUM_GROUP_TRIM_DB,
        ratio: 4,
        attackMs: 1,
        releaseMs: 45,
        kneeDb: 4,
        sidechainHighpassHz: 65,
      }),
      effect("maximizer", { thresholdDb: -3, ceilingDb: -3, character: 0, releaseMs: 80 }),
    ],
  });
  // The key is post-fader. The thresholds account for the kick's group trim.
  for (const bus of [subBus, bassBus, rackBus]) percussion.kickBus.send(bus, { ratio: 1, sidechain: true });
  return { subBus, lowBus, bassBus, rackBus };
}

/** Shared drive after the individually clipped bass cuts and final-chorus pickups. */
export const RACK_DRIVE_DB = 8;

/** Integrated loudness of the master. The maximizer push below was fitted to it on the full render. */
export const MASTER_LOUDNESS_LUFS = -10.3;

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
    // Longer recovery avoids chasing the low sine on every half cycle.
    effect("maximizer", { thresholdDb: -13.5, ceilingDb: -1.5, character: 0, releaseMs: 75, stereoLink: 1 }),
    // Catch remaining overshoots. Verify reconstructed peak on the finished PCM.
    effect("limiter", { ceilingDb: -1.3, releaseMs: 50 }),
  ];
  // Leave space for the kick above the sustained bass before the maximizer.
  // Utility gain maps −24…24 dB linearly. Ease back up under the chorus pickup.
  const trim = p.master.inserts.findIndex((fx) => fx.pluginId === "oxitone.utility");
  const headroom = (24 - 1.4) / 48;
  p.master.automate(
    `insert.${trim}.parameter.gainDb`,
    automation.curve(
      [
        { beat: 0, value: 0.5 },
        { beat: form.dropII * 4 - 0.5, value: 0.5 },
        { beat: form.dropII * 4, value: headroom },
        { beat: form.finale * 4 - 1, value: headroom },
        { beat: form.finale * 4 + 1, value: 0.5 },
      ],
      "smooth",
    ),
  );
}
