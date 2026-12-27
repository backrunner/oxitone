import { effect, type EffectRef, type MixerChannel, type Project } from "@oxitone/core";
import { dB, DRUM_GROUP_TRIM_DB, inputTrim } from "./gain-staging.js";

/**
 * The backbeat has to clear a wall of growls. The snare sends to the group at unity, every other member
 * this much less, and the input of the group adds it back, so the snare's own bus keeps its headroom.
 */
export const SNARE_LIFT_DB = 2.5;

/**
 * Kick, snare and tops keep their own processing, then meet on one glue bus.
 * A group is an ordinary mixer channel: members send to it and stop feeding Master directly.
 */
export function createDrumBuses(p: Project) {
  const drumBus = p.addMixerChannel({
    name: "Drums · glue",
    inserts: [
      effect("utility", { gainDb: DRUM_GROUP_TRIM_DB + SNARE_LIFT_DB }),
      effect("busCompressor", {
        thresholdDb: -10,
        ratio: 2.5,
        attackMs: 22,
        releaseMs: 110,
        autoRelease: 1,
        kneeDb: 6,
        sidechainHpHz: 120,
        parallelMix: 0.42,
        makeupDb: 3,
      }),
      // Shave the transients here, where a clip is a crack of the snare. Left alone they would set the
      // level of the whole master and keep the bass underneath the kit.
      effect("clipper", { mode: 0, driveDb: 6.5, outputDb: -6.5 }),
    ],
  });
  const member = (name: string, inserts: EffectRef[]) => {
    const bus = p.addMixerChannel({ name, inserts });
    bus.masterSendRatio = 0;
    bus.send(drumBus, { ratio: dB(-DRUM_GROUP_TRIM_DB - SNARE_LIFT_DB) });
    return bus;
  };
  /**
   * Every member except the build roll ends in a low-pass that stays open in the drops. `drum-motion.ts`
   * closes it where the kit enters or leaves. Kick, snare, toms and rim click share one cutoff.
   * Hats and cymbals follow their own, which never falls far enough to remove them.
   */
  const toned = (name: string, inserts: EffectRef[], slope: 0 | 1) => ({
    bus: member(name, [...inserts, effect("filter", { mode: 0, slope, cutoffHz: 20000, resonance: 0.707 })]),
    tone: `insert.${inserts.length}.parameter.cutoffHz`,
  });
  const shells: { bus: MixerChannel; tone: string }[] = [];
  const shell = (name: string, inserts: EffectRef[]) => {
    const lane = toned(name, inserts, 1);
    shells.push(lane);
    return lane.bus;
  };

  const kickBus = shell("Kick · detector", [
    inputTrim("kick"),
    effect("eq", {
      "band1.freqHz": 58,
      "band1.gainDb": 2.5,
      "band2.freqHz": 290,
      "band2.q": 1.1,
      "band2.gainDb": -4,
      "band3.freqHz": 3600,
      "band3.q": 0.9,
      "band3.gainDb": 5,
    }),
    effect("transientShaper", { attackDb: 4, sustainDb: -2, attackMs: 4, releaseMs: 90 }),
    effect("clipper", { mode: 1, driveDb: 3, outputDb: 2 - DRUM_GROUP_TRIM_DB }),
  ]);
  const snareBus = shell("Snare · backbeat", [
    inputTrim("snare"),
    effect("filter", { mode: 1, cutoffHz: 105, resonance: 0.707 }),
    effect("eq", {
      "band2.freqHz": 205,
      "band2.q": 1.3,
      "band2.gainDb": 2,
      "band3.freqHz": 780,
      "band3.q": 1.4,
      "band3.gainDb": -2.5,
      "band4.freqHz": 5200,
      "band4.gainDb": -4,
    }),
    effect("transientShaper", { attackDb: 3.5, sustainDb: 9, attackMs: 3, releaseMs: 180 }),
    effect("clipper", { mode: 1, driveDb: 5, outputDb: 2 - DRUM_GROUP_TRIM_DB }),
  ]);
  const tops = toned(
    "Tops · hats and cymbals",
    [
      inputTrim("tops"),
      effect("filter", { mode: 1, slope: 1, cutoffHz: 420, resonance: 0.707 }),
      effect("eq", {
        "band3.freqHz": 3400,
        "band3.q": 1.2,
        "band3.gainDb": -2,
        "band4.freqHz": 9500,
        "band4.gainDb": 0.5,
      }),
      effect("stereoImager", { lowHz: 300, highHz: 4000, lowWidth: 0.6, midWidth: 1.15, highWidth: 1.35 }),
    ],
    0,
  );
  const topBus = tops.bus;
  const fillBus = shell("Fills · toms and ghost snares", [
    effect("filter", { mode: 1, cutoffHz: 72, resonance: 0.707 }),
    effect("transientShaper", { attackDb: 3, sustainDb: 1, attackMs: 4, releaseMs: 140 }),
  ]);
  const percBus = shell("Percussion · rim click", [
    effect("filter", { mode: 1, slope: 1, cutoffHz: 210, resonance: 0.707 }),
    effect("transientShaper", { attackDb: 2, sustainDb: -1, attackMs: 3, releaseMs: 120 }),
    effect("stereoImager", { lowHz: 300, highHz: 4000, lowWidth: 0.8, midWidth: 1.2, highWidth: 1.3 }),
  ]);
  const buildBus = member("Build · snare roll", [
    inputTrim("build"),
    effect("filter", { mode: 1, cutoffHz: 150, resonance: 0.707 }),
  ]);

  // The short room binds the kit together and gives the kick's beater a place. The plate gives the
  // backbeat its long tail.
  const room = p.addMixerChannel({
    name: "Drums · short room",
    inserts: [effect("reverb", { decaySeconds: 0.48, predelayMs: 8, highpassHz: 380, lowpassHz: 6800, damping: 0.55 })],
  });
  const plate = p.addMixerChannel({
    name: "Snare · plate",
    inserts: [
      effect("reverb", {
        decaySeconds: 1.35,
        predelayMs: 22,
        highpassHz: 520,
        lowpassHz: 8800,
        damping: 0.38,
      }),
      effect("eq", { "band2.freqHz": 1900, "band2.q": 0.8, "band2.gainDb": 1.5 }),
    ],
  });
  // Kick and snare already leave their clippers at the lower level, so they send to the group
  // and the rooms by that much more.
  const louder = dB(DRUM_GROUP_TRIM_DB);
  kickBus.send(drumBus, { ratio: dB(-SNARE_LIFT_DB) });
  const lift = dB(SNARE_LIFT_DB);
  snareBus.send(drumBus, { ratio: 1 });
  snareBus.send(room, { ratio: 0.14 * louder * lift });
  snareBus.send(plate, { ratio: 0.26 * louder * lift });
  fillBus.send(room, { ratio: 0.22 });
  fillBus.send(plate, { ratio: 0.1 });
  buildBus.send(room, { ratio: 0.2 });
  topBus.send(room, { ratio: 0.06 });
  kickBus.send(room, { ratio: 0.05 * louder });
  percBus.send(room, { ratio: 0.24 });
  percBus.send(plate, { ratio: 0.08 });
  return { drumBus, shells, topTone: tops.tone, kickBus, snareBus, topBus, fillBus, percBus, buildBus, room, plate };
}
