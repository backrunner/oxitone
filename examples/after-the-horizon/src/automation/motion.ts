import type { AutomationSource, MixerChannel } from "@oxitone/core";
import type { DrumArrangement } from "../score/drum-arrangement.js";
import { dropPhrases, dropStarts, form, seams } from "../score/form.js";
import type { Mix } from "../mix/mix.js";
import { automation } from "../shared.js";
import { undertow } from "../score/undertow.js";
import { clearBeforeDrops } from "./space-motion.js";
import { dB, STAGE } from "../mix/gain-staging.js";

interface Duck {
  beat: number;
  /** Gain at the bottom of the dip, 0…1. */
  floor: number;
  /** Beats from the onset until the bus is back at unity. */
  length: number;
  /** Beats of lead-in before the onset. */
  before?: number;
}

/**
 * Gain envelope written from the real drum onsets: every hit dips its bus and recovers in its own pocket.
 * This is the scored equivalent of a sidechain compressor, exact to the frame and independent of the kick level.
 */
export function duck(events: readonly Duck[]): AutomationSource {
  const dips = events.map(({ beat, floor, length, before = 0.02 }) => ({
    start: beat - before,
    bottom: beat,
    hold: beat + length * 0.2,
    end: beat + length,
    floor,
  }));
  const times = new Set([0, ...dips.flatMap((d) => [d.start, d.bottom, d.hold, d.end])]);
  const points = [...times]
    .filter((beat) => beat >= 0)
    .sort((a, b) => a - b)
    .map((beat) => {
      let value = 1;
      for (const d of dips) {
        if (beat <= d.start || beat >= d.end) continue;
        const depth =
          beat < d.bottom
            ? (beat - d.start) / (d.bottom - d.start)
            : beat > d.hold
              ? (d.end - beat) / (d.end - d.hold)
              : 1;
        value = Math.min(value, 1 - (1 - d.floor) * depth);
      }
      return { beat, value };
    });
  return automation.curve(points, "smooth");
}

/** Bus level is normalized 0…1 for a physical gain of 0…2. Every bus fader carries `STAGE`. */
const atUnity = (gain: AutomationSource) => automation.scale(gain, 0.5 * STAGE);

/** Physical gain per bar for a bus, as a smooth curve in fader units. */
const levels = (shape: readonly (readonly [bar: number, gain: number])[]) =>
  automation.curve(
    shape.map(([bar, gain]) => ({ beat: bar * 4, value: (gain * STAGE) / 2 })),
    "smooth",
  );

const inDrop = (beat: number) => dropPhrases.some(({ start }) => beat >= start * 4 && beat < (start + 8) * 4);

/** Fade in over the pre-drop gap and back out in the fill, before the piano lands. */
function dropMix(bus: MixerChannel, plugin: "clipper" | "compressor", wet: number) {
  const slot = bus.inserts.findIndex((insert) => insert.pluginId === `oxitone.${plugin}`);
  if (slot < 0) throw new Error(`Missing ${plugin} on ${bus.name}`);
  bus.automate(
    `insert.${slot}.mix`,
    automation.curve(
      [
        { beat: 0, value: 0 },
        ...dropStarts.flatMap((start, i) => [
          { beat: start * 4 - 0.25, value: 0 },
          { beat: start * 4, value: wet },
          { beat: seams[i]! * 4 - 0.75, value: wet },
          { beat: seams[i]! * 4 - 0.25, value: 0 },
        ]),
      ],
      "smooth",
    ),
  );
}

export function applyDucking(mix: Mix, drums: DrumArrangement) {
  dropMix(mix.synthBus, "clipper", 0.48);
  dropMix(mix.leadBus, "clipper", 0.36);
  dropMix(mix.subBus, "compressor", 1);
  const { kickHits: kicks, backbeats: snares } = drums;
  // A soft kick ducks less: the dip scales with the strength of the hit that causes it.
  const onKick = (floor: number, length: number) =>
    kicks.map(({ beat, weight }) => ({ beat, floor: 1 - (1 - floor) * weight, length }));
  const onSnare = (floor: number, length: number, before = 0.02) =>
    snares.map(({ beat, weight }) => ({ beat, floor: 1 - (1 - floor) * weight, length, before }));

  // Let the chorus sine inherit the weight of the E pedal. It plays
  // more quietly than Pressure, so keep the lift through the first F#.
  const subWeight = levels([
    [0, 1],
    [form.dropII - 0.04, 1],
    [form.dropII, dB(4.4)],
    [form.finale - 0.5, dB(4.4)],
    [form.finale, dB(4)],
    [form.finale + 1.75, dB(4)],
    [form.finale + 4, 1],
  ]);
  // Keep the short lead-in to the transient. Hand the rest of the dip to
  // the kick detector instead of stacking two full recovery envelopes.
  const onPressure = (beat: number) => beat >= form.dropII * 4 && beat < form.finale * 4;
  const subKicks = kicks.map(({ beat, weight }) => {
    if (!inDrop(beat)) return { beat, floor: 1 - 0.94 * weight, length: 0.42 };
    return { beat, floor: 1 - 0.92 * weight, length: onPressure(beat) ? 0.27 : 0.33 };
  });
  // Dip into each backbeat without turning off the low oscillator.
  const subSnares = onSnare(0.55, 0.3).map((hit) =>
    onPressure(hit.beat) ? { ...hit, before: 0.24, length: 0.38, floor: 0.28 } : hit,
  );
  const subDuck = duck([...subKicks, ...subSnares]);
  mix.subBus.automate("level", automation.multiply(subWeight, subDuck));
  mix.lowBus.automate("level", atUnity(duck([...onKick(0.2, 0.4), ...onSnare(0.4, 0.4)])));
  // Release the snare dip before the first bass cut, a sixteenth after the hit.
  const rackDips = onSnare(0.45, 0.4, 0.3).map((hit) => (onPressure(hit.beat) ? { ...hit, length: 0.19 } : hit));
  mix.rackBus.automate("level", atUnity(duck(rackDips)));
  // Let the landing chord bloom out of the kick, then yield to the piano over one bar.
  const landing = form.breakdown * 4;
  const release = automation.curve(
    [
      { beat: landing + 0.5, value: 1 },
      { beat: landing + 1.5, value: 0.58 },
      { beat: landing + 2.5, value: 0.48 },
      { beat: landing + 4, value: 0 },
      { beat: landing + 8, value: 1 },
    ],
    "smooth",
  );
  // Ride the thicker stack after the chord limiter. Take the lift back out in
  // the last fill so the piano inherits the original landing level.
  const chordWeight = levels([
    [0, 1],
    [form.dropI - 0.25, 1],
    [form.dropI, dB(1.8)],
    [form.breakdown - 0.5, dB(1.8)],
    [form.breakdown, 1],
    [form.dropII - 0.25, 1],
    [form.dropII, dB(1.5)],
    [form.reprise - 0.5, dB(1.5)],
    [form.reprise, 1],
  ]);
  // Start ducking the stacked chords before the snare cracks through the middle.
  const backbeats = onSnare(0.3, 0.6, 0.1).map((hit) => (inDrop(hit.beat) ? { ...hit, before: 0.34 } : hit));
  const chords = duck([...onKick(0.24, 0.72), ...backbeats]);
  mix.synthBus.automate("level", automation.multiply(chordWeight, automation.multiply(chords, release)));
  // Bring the calls forward, returning to unison level for the last upbeat.
  const leadGain = levels([
    [0, 1],
    [form.dropII, 1],
    [form.dropII + 0.25, dB(0.9)],
    [form.finale - 0.5, dB(0.9)],
    [form.finale, 1],
  ]);
  const leadDuck = duck([...onKick(0.62, 0.4), ...onSnare(0.6, 0.35)]);
  mix.leadBus.automate("level", automation.multiply(leadGain, leadDuck));
  // The pluck starts its figure on the kick. A shallow dip leaves the first note of the motif audible.
  mix.pulseBus.automate("level", atUnity(duck(onKick(0.7, 0.4))));
  // Pull the chord tail behind the first vowel. The hall is back up
  // before each snare, including the last answer into the chorus.
  const handoffs = undertow.flatMap(({ bed, pulls }, i) => {
    if (!bed) return [];
    const beat = (form.dropII + i) * 4 + pulls[0]!.start;
    return [{ beat, floor: 0.5, length: 2.15, before: 0.4 }];
  });
  const hall = duck([...onKick(0.5, 0.6), ...onSnare(0.6, 0.4), ...handoffs]);
  mix.hall.automate("level", atUnity(automation.multiply(hall, clearBeforeDrops())));

  // The sustained voices swell under the hand-offs and stay out of the way inside the drops.
  const bed = levels([
    [0, 0],
    [2, 0.08],
    [4, 0.2],
    [6, 0.25],
    [12, 0.34],
    [20, 0.43],
    [23.5, 0.35],
    [23.8, 0.05],
    [24, 0.5],
    [38, 0.52],
    [39.8, 0.36],
    [40, 0.31],
    [43.5, 0.32],
    [48, 0.38],
    [54, 0.45],
    [57, 0.43],
    [64, 0.44],
    [71.5, 0.36],
    [71.8, 0.05],
    [72, 0.3],
    [79.5, 0.3],
    [80, 0.55],
    [94, 0.58],
    [form.reprise, 0.42],
    [form.reprise + 3, 0.36],
    [form.outro, 0.18],
    [form.outro + 4, 0.12],
    [form.end - 0.2, 0],
  ]);
  mix.innerBus.automate("level", automation.multiply(bed, duck([...onKick(0.4, 0.7), ...onSnare(0.6, 0.4)])));

  // The piano bus leans forward wherever it carries the tune alone.
  mix.keysBus.automate(
    "level",
    levels([
      [0, 2],
      [8, 1.9],
      [14, 1.4],
      [16, 1],
      [form.breakdown - 1, 1],
      [form.breakdown, 1.6],
      [form.buildII + 4, 1.6],
      [form.buildII + 7, 1],
      [form.reprise - 2.5, 1],
      [form.reprise - 0.5, 1.75],
      // The compressor holds the last chord up, so the fader lets it go before the end marker.
      [form.end - 1.5, 1.75],
      [form.end, 0.9],
    ]),
  );
}
