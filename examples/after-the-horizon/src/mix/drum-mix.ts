import { effect, type Project } from "@oxitone/core";
import { electronicKit } from "../instruments/electronic-kit.js";
import type { SongAssets } from "../instruments/acoustic-assets.js";
import { createDrumBuses } from "./drum-buses.js";
import { under } from "./gain-staging.js";
import { kickClick, snareAir } from "../instruments/fx-patches.js";

/** Fader of the sampled kick. `build-motion.ts` lowers it under the snare roll and returns to this value. */
export const kickLevel = 1.18 * under("kick");

/**
 * The kit is electronic at its core and acoustic at its edges. Kick, snare, clap, hats, toms, rim,
 * ride and a crash are processed one-shots from the EDM kit. Each backbeat stacks four layers on one
 * track: the Circuit body, the sampled snare, a late clap and a burst of filtered noise. A recorded
 * crash, tambourine, maracas and hand drums play around them.
 */
export function createDrumMix(p: Project, assets: SongAssets) {
  const buses = createDrumBuses(p);
  const kit = electronicKit();
  // One compressed sample carries the sub, the knock and the click of the kick.
  const kick = p.addChannel({
    name: "EDM · punch kick",
    instrument: assets.edmShells,
    mixerChannelId: buses.kickBus.id,
    level: kickLevel,
  });
  const click = p.addChannel({
    name: "Click · kick attack",
    instrument: kickClick(),
    mixerChannelId: buses.kickBus.id,
    level: 0.9 * under("kick"),
  });
  const snare = p.addChannel({
    name: "Circuit · snare body",
    mixerChannelId: buses.snareBus.id,
    level: 1.55 * under("snare"),
    // F#3, the tonic. The sampled snare above it is tuned to the same note.
    instrument: { ...kit, parameters: { ...kit.parameters, snareTune: 185, snareSnap: 0.72, snareDecay: 1.5 } },
  });
  const snareTop = p.addChannel({
    name: "EDM · snare",
    instrument: assets.edmShells,
    mixerChannelId: buses.snareBus.id,
    level: 1.06 * under("snare"),
  });
  const clap = p.addChannel({
    name: "EDM · clap",
    instrument: assets.edmKit,
    mixerChannelId: buses.snareBus.id,
    level: 0.8 * under("snare"),
    effectChain: [effect("filter", { mode: 1, cutoffHz: 420, resonance: 0.707 })],
  });
  const air = p.addChannel({
    name: "Air · snare tail",
    instrument: snareAir(),
    mixerChannelId: buses.snareBus.id,
    level: 0.36 * under("snare"),
  });
  // Two closed samples split at velocity 64: onbeats play the short one, offbeats the brighter one.
  const hats = p.addChannel({
    name: "EDM · open and closed hats",
    instrument: assets.edmKit,
    mixerChannelId: buses.topBus.id,
    level: 1.6 * under("tops"),
  });
  const shaker = p.addChannel({
    name: "Hands · maracas",
    instrument: assets.handKit,
    mixerChannelId: buses.topBus.id,
    level: 1.06 * under("tops"),
    pan: 0.28,
  });
  const crash = p.addChannel({
    name: "Rock · crash",
    instrument: assets.rockKit,
    mixerChannelId: buses.topBus.id,
    level: 1.25 * under("tops"),
  });
  const ride = p.addChannel({
    name: "EDM · ride and crash layer",
    instrument: assets.edmKit,
    mixerChannelId: buses.topBus.id,
    level: 0.6 * under("tops"),
  });
  const toms = p.addChannel({
    name: "EDM · tom and snare fills",
    instrument: assets.edmKit,
    mixerChannelId: buses.fillBus.id,
    level: 0.8,
  });
  // Below velocity 64 the kit plays its short snare, which is the ghost stroke.
  const ghost = p.addChannel({
    name: "EDM · ghost strokes",
    instrument: assets.edmKit,
    mixerChannelId: buses.fillBus.id,
    level: 0.52,
  });
  const stick = p.addChannel({
    name: "EDM · rim click",
    instrument: assets.edmKit,
    mixerChannelId: buses.percBus.id,
    level: 0.58,
    pan: -0.22,
  });
  const tambourine = p.addChannel({
    name: "Hands · tambourine",
    instrument: assets.handKit,
    mixerChannelId: buses.percBus.id,
    level: 1.3,
    pan: 0.3,
    // The jingles peak above 12 kHz, where nothing else in the kit plays.
    effectChain: [effect("filter", { mode: 0, cutoffHz: 10000, resonance: 0.707 })],
  });
  const hands = p.addChannel({
    name: "Hands · bongos and congas",
    instrument: assets.handKit,
    mixerChannelId: buses.percBus.id,
    level: 1,
    pan: -0.3,
  });
  const roll = p.addChannel({
    name: "Circuit · build snare roll",
    mixerChannelId: buses.buildBus.id,
    level: 0.8 * under("build"),
    instrument: { ...kit, parameters: { ...kit.parameters, snareSnap: 0.55 } },
  });
  return {
    ...buses,
    kick,
    click,
    snare,
    snareTop,
    clap,
    air,
    hats,
    shaker,
    crash,
    ride,
    toms,
    ghost,
    stick,
    tambourine,
    hands,
    roll,
  };
}
