import { effect, type MixerChannel, type Project } from "@oxitone/core";
import { under } from "./gain-staging.js";
import { createGrowlRack } from "./growl-rack.js";
import { surgeBass } from "../instruments/growl-patches.js";
import { foundationBass, reeseBass, screechBass, subBass, wubBass, yoiBass } from "../instruments/bass-patches.js";

interface BassBuses {
  subBus: MixerChannel;
  lowBus: MixerChannel;
  bassBus: MixerChannel;
  rackBus: MixerChannel;
}

/** The pickup growls of the choruses share one kick-keyed bus. The Undertow rack has its own. */
export function createBassChannels(p: Project, { subBus, lowBus, bassBus, rackBus }: BassBuses) {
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
    level: under("growl"),
    effectChain: [
      effect("distortion", { mode: 3, driveDb: 14, outputDb: -6, toneHz: 9000, bias: 0.15 }, { mix: 0.75 }),
      effect("nonlinearFilter", { mode: 0, cutoffHz: 9000, resonance: 0.18, driveDb: 5, outputDb: -3 }),
    ],
  });
  const wub = p.addChannel({
    name: "Growl · wub",
    instrument: wubBass(),
    mixerChannelId: bassBus.id,
    level: 0.74 * under("growl"),
    effectChain: [
      effect("distortion", { mode: 0, driveDb: 16, outputDb: -6, toneHz: 7000 }, { mix: 0.8 }),
      // Drive the low fundamental for its harmonics, then leave it to the sine.
      effect("filter", { mode: 1, slope: 1, cutoffHz: 80, resonance: 0.707 }),
      effect("phaser", { rateHz: 0.4, depth: 0.5, centerHz: 1400, feedback: 0.4 }, { mix: 0.2 }),
    ],
  });
  const screech = p.addChannel({
    name: "Growl · screech",
    instrument: screechBass(),
    mixerChannelId: bassBus.id,
    level: 1.55 * under("growl"),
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
  const rack = createGrowlRack(p, rackBus);
  const surge = p.addChannel({
    name: "Undertow · Surge",
    instrument: surgeBass(),
    mixerChannelId: lowBus.id,
    level: 1.22 * under("bassline"),
    effectChain: [
      // Reserve the fundamental for Pressure before driving the shared harmonics.
      effect("filter", { mode: 1, slope: 1, cutoffHz: 71, resonance: 0.707 }),
      effect("eq", {
        "band1.freqHz": 138,
        "band1.gainDb": 3,
        "band2.freqHz": 178,
        "band2.q": 1.15,
        "band2.gainDb": 5.4,
        "band4.freqHz": 820,
        "band4.gainDb": -4,
      }),
      effect("distortion", { mode: 0, driveDb: 8, outputDb: -5.5, toneHz: 2400 }, { mix: 0.8 }),
    ],
  });
  return { sub, foundation, yoi, wub, screech, reese, surge, ...rack };
}
