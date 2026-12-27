import { effect, type EffectRef, type InstrumentRef, type MixerChannel, type Project } from "@oxitone/core";
import { chainsawBass, chipPulse, mawGrowl, pistonStab, razorLead } from "../instruments/growl-patches.js";

const highpass = (cutoffHz: number) => effect("filter", { mode: 1, slope: 1, cutoffHz, resonance: 0.707 });

/**
 * The resampling chain of a hard bass: drive the raw voice, let two post-drive formants speak
 * (`growl-motion.ts` moves them with the vowel), squash all three bands upward, then clip what sticks
 * out. Each voice keeps its lows out of the sub's octave and in the centre.
 */
const SHOUT = {
  /** Bands two and three are the throat and the mouth. */
  throat: (gainDb: number, topDb: number) =>
    effect("eq", {
      "band1.freqHz": 160,
      "band1.gainDb": -2,
      "band2.freqHz": 420,
      "band2.q": 2.4,
      "band2.gainDb": gainDb,
      "band3.freqHz": 1500,
      "band3.q": 2.8,
      "band3.gainDb": gainDb,
      "band4.freqHz": 6500,
      "band4.gainDb": topDb,
    }),
  squash: (depth: number, highGainDb: number) =>
    effect("multibandDynamics", {
      depth,
      time: 0.35,
      upwardDb: 16,
      downwardRatio: 6,
      lowHz: 210,
      highHz: 2600,
      midGainDb: 2,
      highGainDb,
      outputDb: 6,
    }),
};

export type RackVoice = "maw" | "razor" | "chainsaw" | "piston" | "chip";

/** Five voices share one kick-keyed bus. The score plays one of them at a time. */
export function createGrowlRack(
  p: Project,
  rackBus: MixerChannel,
): Record<RackVoice, ReturnType<Project["addChannel"]>> {
  const voice = (name: string, instrument: InstrumentRef, level: number, effectChain: EffectRef[]) =>
    p.addChannel({ name, instrument, mixerChannelId: rackBus.id, level, effectChain });
  return {
    maw: voice("Rack · maw", mawGrowl(), 0.5, [
      highpass(85),
      effect("distortion", { mode: 2, driveDb: 7, outputDb: -3, toneHz: 14000 }),
      SHOUT.throat(12, 2),
      SHOUT.squash(0.85, 5),
      effect("distortion", { mode: 0, driveDb: 9, outputDb: -5, toneHz: 15000 }),
      effect("spreader", { width: 1.35, amount: 0.5, bassMonoHz: 260 }),
      effect("clipper", { mode: 1, driveDb: 4, outputDb: -3 }),
    ]),
    razor: voice("Rack · razor", razorLead(), 0.42, [
      highpass(190),
      effect("distortion", { mode: 1, driveDb: 8, outputDb: -4, toneHz: 13000 }),
      SHOUT.throat(11, 1),
      SHOUT.squash(0.7, 3),
      effect("flanger", { rateHz: 0.23, delayMs: 1.1, depthMs: 0.7, feedback: 0.45, stereo: 0.7 }, { mix: 0.28 }),
      effect("clipper", { mode: 1, driveDb: 4, outputDb: -3 }),
    ]),
    chainsaw: voice("Rack · chainsaw", chainsawBass(), 0.5, [
      highpass(95),
      effect("distortion", { mode: 0, driveDb: 13, outputDb: -6, toneHz: 15000 }),
      effect("flanger", { rateHz: 0.35, delayMs: 2.4, depthMs: 1.8, feedback: 0.62, stereo: 0.5 }, { mix: 0.42 }),
      SHOUT.squash(0.9, 5),
      effect("distortion", { mode: 1, driveDb: 5, outputDb: -3, toneHz: 15000 }),
      effect("spreader", { width: 1.5, amount: 0.6, bassMonoHz: 240 }),
      effect("clipper", { mode: 1, driveDb: 4, outputDb: -3 }),
    ]),
    piston: voice("Rack · piston", pistonStab(), 0.6, [
      highpass(90),
      effect("distortion", { mode: 2, driveDb: 9, outputDb: -4, toneHz: 15000 }),
      effect("resonator", { frequencyHz: 185, decaySeconds: 0.09, spread: 0.4, brightness: 0.7 }, { mix: 0.22 }),
      SHOUT.squash(0.7, 4),
      effect("clipper", { mode: 1, driveDb: 5, outputDb: -3 }),
    ]),
    chip: voice("Rack · chip", chipPulse(), 0.62, [
      effect("bitcrush", { bits: 9, rateHz: 24000 }, { mix: 0.35 }),
      highpass(220),
      effect("distortion", { mode: 0, driveDb: 7, outputDb: -3, toneHz: 15000 }),
      SHOUT.squash(0.5, 3),
      effect("clipper", { mode: 1, driveDb: 2, outputDb: -2 }),
      effect("delay", { timeBeats: 0.375, feedback: 0.24, pingPong: 1, highpassHz: 600, ducking: 0.6 }, { mix: 0.16 }),
    ]),
  };
}
