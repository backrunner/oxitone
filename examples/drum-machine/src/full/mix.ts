import { effect, type Project } from "@oxitone/core";
import type { SongAssets } from "./acoustic-assets.js";
import { createAcousticChannels } from "./acoustic-channels.js";
import {
  foundationBass,
  laserBass,
  neuroGrowlBass,
  reeseBass,
  subBass,
  talkingBass,
  turbineBass,
} from "./bass-patches.js";
import { createBuses } from "./buses.js";
import { createDrumMix } from "./drum-mix.js";
import { subImpactBoom } from "./drum-patches.js";
import { choirPad, chordBody, chordEdge, dropNoiseWall, halo, pulseChords, skyChords } from "./stack-patches.js";
import { crystalKeys, horizonLead, octaveGlassLead, tapeGlass, vocalReedLead } from "./synth-patches.js";

const hp = (cutoffHz: number) => effect("filter", { mode: 1, slope: 0, cutoffHz, resonance: 0.707 });
const lp = (cutoffHz: number) => effect("filter", { mode: 0, slope: 0, cutoffHz, resonance: 0.707 });

/** Electronic chord wall, multi-engine bass/growl arsenal, hero lead stack, and full bus/channel assembly. */
export function createMix(p: Project, assets: SongAssets) {
  const percussion = createDrumMix(p, assets);
  const buses = createBuses(p, percussion);
  const { keysBus, orchBus, synthBus, leadBus, subBus, lowBus, bassBus, music } = buses;
  const acoustic = createAcousticChannels(p, assets, keysBus, orchBus, music);

  const saw = p.addChannel({
    name: "Sky · 7 + 3 supersaw",
    instrument: skyChords(),
    mixerChannelId: synthBus.id,
    level: 1.48,
    effectChain: [effect("saturator", { curve: 0, oversample: 1, driveDb: 3.5, outputDb: -1.8 }, { mix: 0.28 })],
  });
  const body = p.addChannel({
    name: "Sky · center chord body",
    instrument: chordBody(),
    mixerChannelId: synthBus.id,
    level: 0.48,
    effectChain: [hp(200), lp(4200)],
  });
  const pulse = p.addChannel({
    name: "Sky · upper pulse texture",
    instrument: pulseChords(),
    mixerChannelId: synthBus.id,
    level: 0.52,
    effectChain: [hp(1150), effect("spreader", { width: 1.2, amount: 0.15, bassMonoHz: 950 })],
  });
  const edge = p.addChannel({
    name: "Sky · distorted chord edge",
    instrument: chordEdge(),
    mixerChannelId: music.id,
    level: 0.48,
    effectChain: [
      hp(280),
      effect("distortion", { mode: 3, driveDb: 8.5, outputDb: -6, toneHz: 5200 }, { mix: 0.48 }),
      lp(5800),
    ],
  });
  const choir = p.addChannel({
    name: "Choir · vocal formant pad",
    instrument: choirPad(),
    mixerChannelId: synthBus.id,
    level: 0.44,
    effectChain: [
      hp(260),
      effect("chorus", { rateHz: 0.38, depth: 0.36, delayMs: 14, voices: 1, width: 1.35 }, { mix: 0.3 }),
    ],
  });
  const chordAir = p.addChannel({
    name: "Air · drop chord white noise",
    instrument: dropNoiseWall(),
    mixerChannelId: synthBus.id,
    level: 0.24,
    effectChain: [hp(3400), lp(15500)],
  });
  const shimmer = p.addChannel({
    name: "Halo · upper harmonics",
    instrument: halo(),
    mixerChannelId: synthBus.id,
    level: 0.28,
    effectChain: [hp(1500), effect("autoPan", { rateBeats: 2, depth: 0.32, shape: 0, bassBypassHz: 400 })],
  });

  const sub = p.addChannel({
    name: "Foundation · pure mono sub",
    instrument: subBass(),
    mixerChannelId: subBus.id,
    level: 0.68,
  });
  const subBoom = p.addChannel({
    name: "Foundation · sub impact boom",
    instrument: subImpactBoom(),
    mixerChannelId: subBus.id,
    level: 0.62,
  });
  const foundation = p.addChannel({
    name: "Foundation · harmonic bassline",
    instrument: foundationBass(),
    mixerChannelId: lowBus.id,
    level: 1.48,
    effectChain: [effect("distortion", { mode: 0, driveDb: 7.5, outputDb: -2.0, toneHz: 2200 }, { mix: 0.58 })],
  });
  const growl = p.addChannel({
    name: "Signal · FM turbine",
    instrument: turbineBass(),
    mixerChannelId: bassBus.id,
    level: 1.18,
    effectChain: [
      hp(135),
      effect("distortion", { mode: 0, driveDb: 13.5, outputDb: -7.5, toneHz: 6800 }, { mix: 0.72 }),
      effect("nonlinearFilter", { mode: 0, cutoffHz: 5800, driveDb: 3.0, outputDb: -2.0, resonance: 0.16 }),
    ],
  });
  const vowel = p.addChannel({
    name: "Formant · talking bass",
    instrument: talkingBass(),
    mixerChannelId: bassBus.id,
    level: 1.08,
    effectChain: [
      hp(155),
      effect("distortion", { mode: 3, driveDb: 9.5, outputDb: -6.5, toneHz: 5600 }, { mix: 0.56 }),
      effect("phaser", { rateHz: 0.6, depth: 0.45, centerHz: 1200, feedback: 0.35, stages: 1 }, { mix: 0.22 }),
    ],
  });
  const laser = p.addChannel({
    name: "Laser · sync stab",
    instrument: laserBass(),
    mixerChannelId: bassBus.id,
    level: 0.74,
    effectChain: [
      hp(175),
      effect("distortion", { mode: 2, driveDb: 10, outputDb: -6.5, toneHz: 6200 }, { mix: 0.55 }),
      effect("frequencyShifter", { shiftHz: 18, stereoHz: 6, outputDb: -1 }, { mix: 0.2 }),
    ],
  });
  const neuro = p.addChannel({
    name: "Signal · neuro turnaround chug",
    instrument: neuroGrowlBass(),
    mixerChannelId: bassBus.id,
    level: 1.05,
    effectChain: [
      hp(140),
      effect("distortion", { mode: 1, driveDb: 11, outputDb: -7, toneHz: 5400 }, { mix: 0.62 }),
      effect("transientShaper", { attackDb: 3.0, sustainDb: -1.5, attackMs: 2, releaseMs: 65 }),
    ],
  });
  const reese = p.addChannel({
    name: "Undertow · rounded Reese",
    instrument: reeseBass(),
    mixerChannelId: bassBus.id,
    level: 0.52,
    effectChain: [
      hp(135),
      effect("tape", { driveDb: 4.5, outputDb: -3.5, toneHz: 5200, wow: 0.01, flutter: 0.01 }),
      effect(
        "chorus",
        { rateHz: 0.32, depth: 0.35, delayMs: 11, voices: 0, highpassHz: 240, width: 1.25 },
        { mix: 0.25 },
      ),
    ],
  });

  const lead = p.addChannel({
    name: "Horizon · center lead",
    instrument: horizonLead(),
    mixerChannelId: leadBus.id,
    level: 0.96,
    effectChain: [effect("distortion", { mode: 0, driveDb: 4.5, outputDb: -3, toneHz: 11000 }, { mix: 0.24 })],
  });
  const reedLead = p.addChannel({
    name: "Horizon · vocal reed body",
    instrument: vocalReedLead(),
    mixerChannelId: leadBus.id,
    level: 0.48,
    effectChain: [hp(340), effect("saturator", { curve: 0, oversample: 1, driveDb: 3.5, outputDb: -2 }, { mix: 0.35 })],
  });
  const glassLead = p.addChannel({
    name: "Horizon · octave glass air",
    instrument: octaveGlassLead(),
    mixerChannelId: leadBus.id,
    level: 0.34,
    effectChain: [hp(680), effect("spreader", { width: 1.22, amount: 0.18, bassMonoHz: 600 })],
  });
  const sparkle = p.addChannel({
    name: "Prism · countermelody",
    instrument: tapeGlass(),
    mixerChannelId: leadBus.id,
    pan: -0.22,
    level: 0.34,
  });
  const arp = p.addChannel({
    name: "Orbit · stereo pluck arp",
    instrument: crystalKeys(),
    mixerChannelId: leadBus.id,
    pan: 0.22,
    level: 0.28,
    effectChain: [hp(520), effect("transientShaper", { attackDb: 2.5, sustainDb: -2, attackMs: 2, releaseMs: 75 })],
  });

  return {
    ...acoustic,
    saw,
    body,
    pulse,
    edge,
    choir,
    chordAir,
    shimmer,
    sub,
    subBoom,
    foundation,
    growl,
    vowel,
    laser,
    neuro,
    reese,
    lead,
    reedLead,
    glassLead,
    sparkle,
    arp,
    percussion,
    ...buses,
  };
}
