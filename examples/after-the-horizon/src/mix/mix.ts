import { effect, type InstrumentRef, type MixerChannel, type Project } from "@oxitone/core";
import type { SongAssets } from "../instruments/acoustic-assets.js";
import { createAcousticChannels } from "./acoustic-channels.js";
import { createBassChannels } from "./bass-channels.js";
import { createBuses } from "./buses.js";
import { createDrumMix } from "./drum-mix.js";
import { channelStage, dB, MIX_BUS_DB, STAGE, under } from "./gain-staging.js";
import { buildAir, downlifter, impactNoise, reverseSwell, riserTone, subFall } from "../instruments/fx-patches.js";
import {
  bodySaws,
  buildPluck,
  flareLead,
  haloChords,
  horizonLead,
  innerStrings,
  skyChords,
  starBell,
  voxChop,
} from "../instruments/synth-patches.js";

export function createMix(p: Project, assets: SongAssets) {
  const percussion = createDrumMix(p, assets);
  const buses = createBuses(p, percussion);
  const acoustic = createAcousticChannels(p, assets, buses.keysBus, buses.orchBus);
  const bass = createBassChannels(p, buses);
  const synth = (name: string, instrument: InstrumentRef, bus: MixerChannel, level: number) =>
    p.addChannel({ name, instrument, mixerChannelId: bus.id, level });

  const saw = p.addChannel({
    name: "Sky · wide supersaw",
    instrument: skyChords(),
    mixerChannelId: buses.synthBus.id,
    level: 0.88 * under("chords"),
    effectChain: [effect("chorus", { rateHz: 0.31, depth: 0.3, delayMs: 14, width: 1.6, voices: 1 }, { mix: 0.26 })],
  });
  const halo = synth("Halo · octave shimmer", haloChords(), buses.synthBus, 0.5 * under("chords"));
  const body = synth("Body · centre saws", bodySaws(), buses.synthBus, 0.8 * under("chords"));
  const lead = synth("Horizon · center lead", horizonLead(), buses.leadBus, 0.95 * under("lead"));
  const flare = p.addChannel({
    name: "Flare · octave lead",
    instrument: flareLead(),
    mixerChannelId: buses.leadBus.id,
    level: 0.3 * under("lead"),
    effectChain: [effect("spreader", { width: 1.5, amount: 0.5, bassMonoHz: 400 })],
  });
  const vox = synth("Voice · formant chop", voxChop(), buses.voxBus, 0.7);
  const inner = synth("Inner strings · additive", innerStrings(), buses.innerBus, 0.7 * under("inner"));
  const pluck = p.addChannel({
    name: "Orbit · build pluck",
    instrument: buildPluck(),
    mixerChannelId: buses.pulseBus.id,
    level: 1,
    pan: -0.06,
  });
  const star = p.addChannel({
    name: "Star · glass bell",
    instrument: starBell(),
    mixerChannelId: buses.pulseBus.id,
    level: 0.5,
    pan: 0.2,
  });

  const lift = synth("Air · build breath", buildAir(), buses.fxBus, 0.4);
  const riser = synth("Riser · rising saws", riserTone(), buses.fxBus, 0.3);
  const fall = synth("Air · downlifter", downlifter(), buses.fxBus, 0.4);
  const impact = synth("Impact · arrival noise", impactNoise(), buses.fxBus, 0.45);
  const swell = synth("Swell · reverse noise", reverseSwell(), buses.fxBus, 0.36);
  const boom = synth("Boom · falling sine", subFall(), buses.subBus, 0.5);
  for (const channel of p.channels) channel.level *= channelStage(channel);
  for (const bus of p.mixerChannels)
    if (!bus.isMaster) {
      bus.level *= STAGE;
      if (bus.masterSendRatio !== 0) bus.masterSendRatio = dB(MIX_BUS_DB);
    }
  return {
    ...acoustic,
    ...buses,
    ...bass,
    percussion,
    saw,
    halo,
    body,
    lead,
    flare,
    vox,
    inner,
    pluck,
    star,
    lift,
    riser,
    fall,
    impact,
    swell,
    boom,
  };
}

export type Mix = ReturnType<typeof createMix>;
