import { effect, type Project } from "@oxitone/core";
import { electronicKit } from "../electronic-kit.js";
import type { SongAssets } from "./acoustic-assets.js";
import { createDrumBuses } from "./drum-buses.js";
import {
  buildRiser,
  crashCymbal,
  kickAttack,
  reverseCymbal,
  rideCymbal,
  shaker,
  snareBody,
  snareClap,
  snareTail,
  tomFill,
} from "./drum-patches.js";

const hp24 = (cutoffHz: number) => effect("filter", { mode: 1, slope: 1, cutoffHz, resonance: 0.707 });
const lp12 = (cutoffHz: number) => effect("filter", { mode: 0, slope: 0, cutoffHz, resonance: 0.707 });

/** Hybrid synthetic + multi-sampled electronic/rock/orchestral percussion channels routed to drum buses. */
export function createDrumMix(p: Project, assets: SongAssets) {
  const { kickBus, snareBus, topBus, buildBus } = createDrumBuses(p);

  const kick = p.addChannel({
    name: "Circuit · punch kick",
    instrument: {
      ...electronicKit(),
      parameters: { ...electronicKit().parameters, kickTune: 52, kickSweep: 255, kickDecay: 0.66, kickClick: 0.48 },
    },
    mixerChannelId: kickBus.id,
    level: 1.55,
  });
  const click = p.addChannel({
    name: "Drum · kick attack",
    instrument: kickAttack(),
    mixerChannelId: kickBus.id,
    level: 0.56,
  });
  const electroKick = p.addChannel({
    name: "Electro · sampled punch kick",
    instrument: assets.electroKit,
    mixerChannelId: kickBus.id,
    level: 0.72,
    effectChain: [
      effect("eq", {
        "band2.freqHz": 260,
        "band2.q": 1.2,
        "band2.gainDb": -3.2,
        "band3.freqHz": 4200,
        "band3.q": 0.9,
        "band3.gainDb": 2.0,
      }),
    ],
  });
  const drums = p.addChannel({
    name: "Circuit · snare crack",
    instrument: {
      ...electronicKit(),
      parameters: { ...electronicKit().parameters, snareSnap: 0.64, snareDecay: 1.28 },
    },
    mixerChannelId: snareBus.id,
    level: 0.96,
    effectChain: [lp12(12000)],
  });
  const body = p.addChannel({
    name: "Drum · snare body",
    instrument: snareBody(),
    mixerChannelId: snareBus.id,
    level: 1.28,
    effectChain: [hp24(150)],
  });
  const tail = p.addChannel({
    name: "Drum · snare noise tail",
    instrument: snareTail(),
    mixerChannelId: snareBus.id,
    level: 1.38,
    effectChain: [lp12(9200), effect("spreader", { width: 1.18, amount: 0.16, bassMonoHz: 900 })],
  });
  const clap = p.addChannel({
    name: "Clap · staggered width",
    instrument: snareClap(),
    mixerChannelId: snareBus.id,
    level: 0.96,
    effectChain: [
      hp24(950),
      effect("chorus", { rateHz: 0.8, depth: 0.35, delayMs: 9, voices: 1, width: 1.35 }, { mix: 0.28 }),
    ],
  });
  const liveSnare = p.addChannel({
    name: "Rock · acoustic snare & rim",
    instrument: assets.rockKit,
    mixerChannelId: snareBus.id,
    level: 0.92,
    effectChain: [
      hp24(145),
      effect("transientShaper", { attackDb: 3.0, sustainDb: 1.5, attackMs: 3, releaseMs: 110 }),
      effect("saturator", { curve: 0, oversample: 1, driveDb: 4.5, outputDb: -2 }, { mix: 0.45 }),
    ],
  });
  const tops = p.addChannel({
    name: "Circuit · closed / open hats",
    instrument: electronicKit(),
    mixerChannelId: topBus.id,
    level: 0.72,
  });
  const electroTops = p.addChannel({
    name: "Electro · crisp hats & perc",
    instrument: assets.electroKit,
    mixerChannelId: topBus.id,
    level: 0.64,
    pan: -0.14,
  });
  const ride = p.addChannel({
    name: "Drum · ride metal",
    instrument: rideCymbal(),
    mixerChannelId: topBus.id,
    level: 0.62,
    pan: 0.24,
  });
  const shake = p.addChannel({
    name: "Drum · sixteenth shaker",
    instrument: shaker(),
    mixerChannelId: topBus.id,
    level: 0.38,
    pan: -0.32,
  });
  const impact = p.addChannel({
    name: "Drum · crash arrivals",
    instrument: crashCymbal(),
    mixerChannelId: topBus.id,
    level: 0.74,
  });
  const rockCymbals = p.addChannel({
    name: "Rock · crash & ride bell",
    instrument: assets.rockKit,
    mixerChannelId: topBus.id,
    level: 0.68,
    pan: 0.16,
  });
  const tom = p.addChannel({
    name: "Drum · descending tom fill",
    instrument: tomFill(),
    mixerChannelId: buildBus.id,
    level: 0.62,
    effectChain: [hp24(95)],
  });
  const rockToms = p.addChannel({
    name: "Rock · acoustic tom fills",
    instrument: assets.rockKit,
    mixerChannelId: buildBus.id,
    level: 0.88,
    effectChain: [hp24(85), effect("transientShaper", { attackDb: 3.5, sustainDb: -1.5, attackMs: 4, releaseMs: 120 })],
  });
  const timpani = p.addChannel({
    name: "Orchestral · timpani swells",
    instrument: assets.timpani,
    mixerChannelId: buildBus.id,
    level: 0.78,
    effectChain: [
      effect("eq", {
        "band1.freqHz": 65,
        "band1.gainDb": 1.5,
        "band3.freqHz": 1800,
        "band3.q": 0.9,
        "band3.gainDb": 1.2,
      }),
    ],
  });
  const roll = p.addChannel({
    name: "Circuit · build snare roll",
    instrument: {
      ...electronicKit(),
      parameters: { ...electronicKit().parameters, snareDecay: 0.58, snareSnap: 0.65 },
    },
    mixerChannelId: buildBus.id,
    level: 0.9,
    effectChain: [hp24(310), lp12(10500)],
  });
  const pulse = p.addChannel({
    name: "Circuit · build kick pulse",
    instrument: {
      ...electronicKit(),
      parameters: { ...electronicKit().parameters, kickDecay: 0.5, kickClick: 0.16 },
    },
    mixerChannelId: buildBus.id,
    level: 0.78,
    effectChain: [hp24(90), lp12(2600)],
  });
  const reverse = p.addChannel({
    name: "Drum · reverse cymbal",
    instrument: reverseCymbal(),
    mixerChannelId: buildBus.id,
    level: 0.42,
  });
  const riser = p.addChannel({
    name: "Air · tonal tension riser",
    instrument: buildRiser(),
    mixerChannelId: buildBus.id,
    level: 0.18,
    effectChain: [hp24(700)],
  });
  return {
    kick,
    click,
    electroKick,
    drums,
    body,
    tail,
    clap,
    liveSnare,
    tops,
    electroTops,
    ride,
    shake,
    impact,
    rockCymbals,
    tom,
    rockToms,
    timpani,
    roll,
    pulse,
    reverse,
    riser,
    kickBus,
    snareBus,
    topBus,
    buildBus,
  };
}
