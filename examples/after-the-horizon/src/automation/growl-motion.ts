import type { Channel } from "@oxitone/core";
import type { BassColors } from "../score/drop-bass.js";
import { talkStack } from "../instruments/growl-patches.js";
import type { Mix } from "../mix/mix.js";
import { form } from "../score/form.js";
import { undertow } from "../score/undertow.js";
import { automation, hz, logScale } from "../shared.js";

const slotOf = (channel: Channel, plugin: string) => {
  const slot = channel.effectChain.findIndex((fx) => fx.pluginId === `oxitone.${plugin}`);
  if (slot < 0) throw new Error(`Missing ${plugin} on ${channel.name}`);
  return slot;
};

// Time within the pulse, F1, F2 and filter opening. Draw the vowel out,
// let it brighten for an instant and shut it before the next attack.
const pull = [
  [0, 300, 620, 0.12],
  [0.22, 460, 835, 0.52],
  [0.47, 760, 1250, 1],
  [0.63, 485, 1900, 0.94],
  [0.82, 365, 980, 0.48],
] as const;
const pickup = [
  [0, 300, 620, 0.12],
  [0.5, 760, 1250, 1],
] as const;

type Point = { beat: number; value: number };

function setTalkTone(talk: Channel) {
  // Reset the shared patch while silent, before the short chorus pickups.
  // Unison is mapped from 1–16 voices and detune from 0–100 cents.
  const reset = (wide: number, narrow: number) =>
    automation.curve(
      [
        { beat: 0, value: wide },
        { beat: form.finale * 4, value: narrow },
      ],
      "step",
    );
  talk.automate("oscA.unison", reset((talkStack.unison - 1) / 15, 1 / 15));
  talk.automate("oscA.detune", reset(talkStack.detune / 100, 0.06));
  talk.automate("oscA.spread", reset(talkStack.spread, 0));
  talk.automate("oscA.phaseSpread", reset(talkStack.phaseSpread, 0.1));
  talk.automate("oscA.level", reset(talkStack.level, 1));
  talk.automate("oscB.level", reset(talkStack.level, 1));

  // Pull the settings for the two short chorus pickups from the rack.
  // Drop II gets broader vowels with an independent low-mid band.
  const change = (plugin: string, key: string, value: number, normalize: (v: number) => number) => {
    const slot = slotOf(talk, plugin);
    const original = talk.effectChain[slot]!.parameters[key];
    if (original === undefined) throw new Error(`Missing ${plugin}.${key} on ${talk.name}`);
    talk.automate(`insert.${slot}.parameter.${key}`, reset(normalize(value), normalize(original)));
  };
  const gain = (db: number) => (db + 24) / 48;
  const bandGain = (db: number) => (db + 18) / 36;
  const q = (v: number) => logScale(v, 0.1, 18);
  change("eq", "band1.gainDb", 1, gain);
  change("eq", "band2.q", 2.1, q);
  change("eq", "band2.gainDb", 10, gain);
  change("eq", "band3.q", 2.65, q);
  change("eq", "band3.gainDb", 15, gain);
  // Saturate the vowel once. Keep the last stage soft for occasional peaks.
  change("distortion", "mode", 0, (v) => v / 3);
  change("distortion", "driveDb", 14, (v) => v / 36);
  change("distortion", "outputDb", -5, (v) => (v + 36) / 48);
  change("distortion", "toneHz", 7200, (v) => logScale(v, 200, 20000));
  change("phaser", "feedback", 0.18, (v) => v / 0.9);
  talk.automate(`insert.${slotOf(talk, "phaser")}.mix`, reset(0.16, 0.4));
  change("spreader", "width", 1.08, (v) => v / 2);
  change("spreader", "amount", 0.18, (v) => v);
  change("clipper", "mode", 1, (v) => v);
  change("clipper", "driveDb", 6, (v) => v / 36);
  change("clipper", "outputDb", -4.5, (v) => (v + 24) / 36);
  change("multiband-dynamics", "depth", 0.48, (v) => v);
  change("multiband-dynamics", "lowHz", 345, (v) => logScale(v, 60, 500));
  change("multiband-dynamics", "lowGainDb", 4, bandGain);
  change("multiband-dynamics", "highHz", 2650, (v) => logScale(v, 1000, 8000));
  change("multiband-dynamics", "highGainDb", 6.5, bandGain);
}

/** One vowel drives the low-pass, formants, phaser and post-compressor
 * fader. The reese opens with it. Leave the sub on its own drum envelope. */
export function applyGrowlMotion({ surge, talk, growlSaw }: Mix, spoken: BassColors["talk"]) {
  setTalkTone(talk);
  const weight: Point[] = [{ beat: 0, value: 0.09 }];
  for (const [i, bar] of undertow.entries()) {
    for (const [start, length] of bar.strokes) {
      const beat = (form.dropII + i) * 4 + start;
      weight.push(
        { beat, value: 0.09 },
        { beat: beat + length * 0.45, value: length > 1 ? 0.91 : 0.68 },
        { beat: beat + length, value: 0.09 },
      );
    }
  }

  const shape = spoken.flatMap(({ beat, length, pulses }) => {
    const chorus = beat >= form.finale * 4;
    const path = chorus ? pickup : pull;
    const points = Array.from({ length: pulses }, (_, i) =>
      path.map(([time, first, second, open]) => ({
        beat: beat + (length * (i + time)) / pulses,
        first,
        second,
        open,
      })),
    ).flat();
    points.push({ ...points[0]!, beat: beat + length });
    if (!chorus) {
      for (const point of points) weight.push({ beat: point.beat, value: 0.09 + 0.48 * (point.open - 0.12) });
    }
    return points;
  });
  surge.automate(
    "macro1",
    automation.curve(
      weight.sort((a, b) => a.beat - b.beat),
      "smooth",
    ),
  );

  const trace = (map: (p: (typeof shape)[number]) => number) =>
    automation.curve(
      shape.map((p) => ({ beat: p.beat, value: map(p) })),
      "smooth",
    );
  const vowel = trace(({ open }) => open);
  const lift = (open: number) => 0.2 + 1.03 * open;
  growlSaw.automate("macro1", vowel);
  growlSaw.automate(
    "level",
    trace(({ open, beat }) => (beat >= form.finale * 4 ? 0 : (growlSaw.level / 2) * lift(open))),
  );
  // Track the second formant over a smaller range so that there is still
  // a bed of harmonics between the vowel peaks when they move apart.
  growlSaw.automate(
    `insert.${slotOf(growlSaw, "eq")}.parameter.band2.freqHz`,
    trace(({ second }) => hz(930 + second / 2)),
  );
  const eq = `insert.${slotOf(talk, "eq")}.parameter`;
  talk.automate(
    `${eq}.band2.freqHz`,
    trace(({ first }) => hz(first)),
  );
  talk.automate(
    `${eq}.band3.freqHz`,
    trace(({ second }) => hz(second)),
  );
  talk.automate("macro3", vowel);
  talk.automate(
    "level",
    trace(({ open, beat }) => {
      if (beat >= form.finale * 4) return (talk.level / 2) * (0.45 + 0.55 * open);
      return (talk.level / 2) * lift(open);
    }),
  );
  talk.automate(
    `insert.${slotOf(talk, "phaser")}.parameter.centerHz`,
    trace(({ second }) => logScale(500 * (2700 / second) ** 0.9, 100, 8000)),
  );
}
