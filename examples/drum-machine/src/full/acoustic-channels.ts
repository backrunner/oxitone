import { effect, grandPiano, softPiano, type MixerChannel, type Project } from "@oxitone/core";
import type { SongAssets } from "./acoustic-assets.js";
import { downlifter, noiseFx } from "./drum-patches.js";
import { skyPad } from "./stack-patches.js";
import { chordPluck } from "./synth-patches.js";

const hp = (cutoffHz: number) => effect("filter", { mode: 1, slope: 0, cutoffHz, resonance: 0.707 });
const lp = (cutoffHz: number) => effect("filter", { mode: 0, slope: 0, cutoffHz, resonance: 0.707 });

/** Acoustic pianos, post-rock guitar, concert harp, strings, chord plucks, and atmospheric transition channels. */
export function createAcousticChannels(
  p: Project,
  assets: SongAssets,
  keysBus: MixerChannel,
  orchBus: MixerChannel,
  music: MixerChannel,
) {
  const keys = p.addChannel({
    name: "Soft Piano · intimate intro",
    instrument: softPiano(assets.piano),
    mixerChannelId: keysBus.id,
    level: 0.92,
    effectChain: [
      hp(135),
      effect("eq", {
        "band2.freqHz": 310,
        "band2.q": 1.0,
        "band2.gainDb": -1.4,
        "band4.freqHz": 5800,
        "band4.gainDb": 1.2,
      }),
    ],
  });
  const ornaments = p.addChannel({
    name: "Soft Piano · quiet ornament",
    instrument: softPiano(assets.piano, { velocitySensitivity: 0.62 }),
    mixerChannelId: keysBus.id,
    level: 0.5,
    effectChain: [hp(240), lp(6800)],
  });
  const felt = p.addChannel({
    name: "Felt Piano · warm close bed",
    instrument: softPiano(assets.piano, { velocitySensitivity: 0.5 }),
    mixerChannelId: keysBus.id,
    level: 0.64,
    effectChain: [
      hp(150),
      effect("transientShaper", { attackDb: -5.5, sustainDb: 2.2, attackMs: 8, releaseMs: 180 }),
      effect("tape", { driveDb: 2.4, wow: 0.035, flutter: 0.02, toneHz: 3800, outputDb: -1.2 }, { mix: 0.6 }),
    ],
  });
  const grand = p.addChannel({
    name: "Grand Piano · open breakdown",
    instrument: grandPiano(assets.piano),
    mixerChannelId: keysBus.id,
    level: 0.56,
    effectChain: [hp(165), effect("eq", { "band3.freqHz": 2600, "band3.q": 0.85, "band3.gainDb": 1.0 })],
  });
  const guitar = p.addChannel({
    name: "Clean Guitar · post-rock arpeggio",
    instrument: assets.guitar,
    mixerChannelId: orchBus.id,
    level: 0.68,
    pan: 0.18,
    effectChain: [
      hp(180),
      effect("compressor", { thresholdDb: -18, ratio: 2.6, attackMs: 8, releaseMs: 130, makeupDb: 1.5 }),
      effect(
        "chorus",
        { rateHz: 0.55, depth: 0.42, delayMs: 12, feedback: 0.12, voices: 1, width: 1.3 },
        { mix: 0.34 },
      ),
    ],
  });
  const harp = p.addChannel({
    name: "Concert Harp · crystalline cascade",
    instrument: assets.harp,
    mixerChannelId: orchBus.id,
    level: 0.52,
    pan: -0.22,
    effectChain: [hp(220), effect("exciter", { highHz: 4800, highDriveDb: 4, highAmount: 0.2, lowpassHz: 16000 })],
  });
  const violins = p.addChannel({
    name: "Violin Section · soaring strings",
    instrument: assets.violins,
    mixerChannelId: orchBus.id,
    level: 0.58,
    pan: -0.14,
    effectChain: [hp(240), effect("eq", { "band3.freqHz": 3200, "band3.q": 1.1, "band3.gainDb": -1.2 })],
  });
  const cellos = p.addChannel({
    name: "Cello Section · lyrical warmth",
    instrument: assets.cellos,
    mixerChannelId: orchBus.id,
    level: 0.62,
    pan: 0.14,
    effectChain: [hp(125), lp(4800)],
  });
  const pluck = p.addChannel({
    name: "Ember · chord pluck",
    instrument: chordPluck(),
    mixerChannelId: keysBus.id,
    level: 0.38,
    pan: -0.14,
    effectChain: [hp(280), effect("transientShaper", { attackDb: 2.8, sustainDb: -1.5, attackMs: 2, releaseMs: 80 })],
  });
  const air = p.addChannel({
    name: "Bloom · moving pad",
    instrument: skyPad(),
    mixerChannelId: music.id,
    level: 0.22,
    effectChain: [
      hp(420),
      effect("flanger", { rateHz: 0.08, delayMs: 2.2, depthMs: 1.4, feedback: 0.22, stereo: 0.75 }, { mix: 0.16 }),
    ],
  });
  const lift = p.addChannel({
    name: "Air · filtered build",
    instrument: noiseFx(),
    mixerChannelId: music.id,
    level: 0.24,
    effectChain: [
      hp(900),
      effect("phaser", { rateHz: 0.45, depth: 0.5, centerHz: 1800, feedback: 0.35 }, { mix: 0.25 }),
    ],
  });
  const fall = p.addChannel({
    name: "Air · downlifter",
    instrument: downlifter(),
    mixerChannelId: music.id,
    level: 0.28,
    effectChain: [hp(1200), lp(11500)],
  });
  return { keys, ornaments, felt, grand, guitar, harp, violins, cellos, pluck, air, lift, fall };
}
