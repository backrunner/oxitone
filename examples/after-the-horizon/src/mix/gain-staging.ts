import { effect, type Channel } from "@oxitone/core";

/**
 * Gain staging. Every instrument channel peaks at −6 dBTP or below, every bus at −4.5 dBTP or below,
 * and the sum of the buses at about −6 dBTP before the master chain. Nothing in the mix passes
 * full scale. The master chain alone sets the loudness of the song.
 *
 * Many buses start with a level-dependent stage: a multiband compressor with fixed thresholds, a
 * saturator, a clipper or a limiter. The channels of such a group play `BUS_TRIM_DB` lower than
 * that processing was tuned for, and a trim at the head of the bus adds the same amount back. The
 * meters drop below full scale while every compressor, clipper and limiter sees the level it had.
 */
export const BUS_TRIM_DB = {
  /** Sixteen detuned saws align their phases now and then and peak 17 dB over their average. */
  chords: 9.5,
  lead: 4.5,
  bassline: 4.5,
  inner: 2.5,
  piano: 1.5,
  kick: 1.5,
  snare: 8,
  tops: 4,
  build: 2,
} as const;

type Group = keyof typeof BUS_TRIM_DB;

/** Linear gain of a level change in decibels. */
export const dB = (db: number) => 10 ** (db / 20);

/**
 * A centred stereo stage passes at unity: a sampled voice, a channel and a bus each keep a centred
 * signal at full level. The faders and trims of this mix were balanced with every such stage 3 dB
 * down, so each fader takes those 3 dB per stage itself, and every compressor, clipper and limiter
 * keeps the level it was tuned for.
 */
export const STAGE = Math.SQRT1_2;

/**
 * A panned stage keeps its louder side at unity, where the mix was balanced with both sides on the
 * equal-power law. The fader takes the louder side's equal-power gain: `STAGE` at the centre, more
 * as the pan moves out.
 */
const panStage = (pan: number) => {
  const angle = ((pan + 1) * Math.PI) / 4;
  return Math.max(Math.cos(angle), Math.sin(angle));
};

/** Sampled instruments pass two stages before their bus, their voice and their channel. */
const SAMPLED = new Set(["oxitone.multisampler", "oxitone.drumkit"]);

/** Fader factor of a channel: its own stage at its pan, and the voice stage of a sampled instrument. */
export const channelStage = (channel: Channel) =>
  panStage(channel.pan) * (SAMPLED.has(channel.instrument.pluginId) ? STAGE : 1);

/** Fader factor of a channel in a trimmed group. */
export const under = (group: Group) => dB(-BUS_TRIM_DB[group]);

/** The first insert of a trimmed bus. */
export const inputTrim = (group: Group) => effect("utility", { gainDb: BUS_TRIM_DB[group] });

/**
 * Kick and snare leave their buses this much lower than before, and every other drum bus sends this
 * much less to the drum group. The group's input trim restores the level its compressor and clipper
 * were tuned for.
 */
export const DRUM_GROUP_TRIM_DB = 5;

/**
 * Every bus reaches the master this far below its own fader. At unity the buses of a drop would
 * sum to 2 dB over full scale. At this send the sum peaks near −6 dBFS, the headroom the master
 * chain is set for.
 */
export const MIX_BUS_DB = -8;
