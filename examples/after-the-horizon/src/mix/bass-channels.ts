import { effect, type MixerChannel, type Project } from "@oxitone/core";
import { under } from "./gain-staging.js";
import { createGrowlRack } from "./growl-rack.js";
import { foundationBass, reeseBass, subBass } from "../instruments/bass-patches.js";

interface BassBuses {
  subBus: MixerChannel;
  lowBus: MixerChannel;
  rackBus: MixerChannel;
}

/** The sub, the harmonic bassline of the choruses and the growl rack each have their own bus. */
export function createBassChannels(p: Project, { subBus, lowBus, rackBus }: BassBuses) {
  const sub = p.addChannel({
    name: "Foundation · pure mono sub",
    instrument: subBass(),
    mixerChannelId: subBus.id,
    level: 0.54,
  });
  const foundation = p.addChannel({
    name: "Foundation · harmonic bassline",
    instrument: foundationBass(),
    mixerChannelId: lowBus.id,
    level: 1.2 * under("bassline"),
    effectChain: [effect("distortion", { mode: 0, driveDb: 9, outputDb: -5, toneHz: 5200 }, { mix: 0.8 })],
  });
  const reese = p.addChannel({
    name: "Undertow · reese",
    instrument: reeseBass(),
    mixerChannelId: lowBus.id,
    level: 0.7 * under("bassline"),
  });
  return { sub, foundation, reese, ...createGrowlRack(p, rackBus) };
}
