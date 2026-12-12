import { effect, type MixerChannel, type Project } from "@oxitone/core";
import { under } from "./gain-staging.js";
import { foundationBass, reeseBass, screechBass, subBass, wubBass, yoiBass } from "../instruments/bass-patches.js";

interface BassBuses {
  subBus: MixerChannel;
  lowBus: MixerChannel;
  bassBus: MixerChannel;
}

/** Three growl voices share the mid-bass bus. Each has its own distortion before the common chain. */
export function createBassChannels(p: Project, { subBus, lowBus, bassBus }: BassBuses) {
  const sub = p.addChannel({
    name: "Foundation · pure mono sub",
    instrument: subBass(),
    mixerChannelId: subBus.id,
    level: 0.36,
  });
  const foundation = p.addChannel({
    name: "Foundation · harmonic bassline",
    instrument: foundationBass(),
    mixerChannelId: lowBus.id,
    level: 1.2 * under("bassline"),
  });
  const yoi = p.addChannel({
    name: "Growl · yoi",
    instrument: yoiBass(),
    mixerChannelId: bassBus.id,
    level: 1,
    effectChain: [
      effect("distortion", { mode: 3, driveDb: 14, outputDb: -6, toneHz: 9000, bias: 0.15 }, { mix: 0.75 }),
      effect("nonlinearFilter", { mode: 0, cutoffHz: 9000, resonance: 0.18, driveDb: 5, outputDb: -3 }),
    ],
  });
  const wub = p.addChannel({
    name: "Growl · wub",
    instrument: wubBass(),
    mixerChannelId: bassBus.id,
    level: 0.8,
    effectChain: [
      effect("distortion", { mode: 0, driveDb: 12, outputDb: -6, toneHz: 6500 }, { mix: 0.7 }),
      effect("phaser", { rateHz: 0.4, depth: 0.5, centerHz: 1400, feedback: 0.4 }, { mix: 0.3 }),
    ],
  });
  const screech = p.addChannel({
    name: "Growl · screech",
    instrument: screechBass(),
    mixerChannelId: bassBus.id,
    level: 1.55,
    effectChain: [
      effect("distortion", { mode: 2, driveDb: 16, outputDb: -3, toneHz: 7000 }, { mix: 0.7 }),
      effect("flanger", { rateHz: 0.3, delayMs: 1.6, depthMs: 1.1, feedback: 0.5, stereo: 0.6 }, { mix: 0.35 }),
    ],
  });
  const reese = p.addChannel({
    name: "Undertow · reese",
    instrument: reeseBass(),
    mixerChannelId: lowBus.id,
    level: 0.7 * under("bassline"),
  });
  return { sub, foundation, yoi, wub, screech, reese };
}
