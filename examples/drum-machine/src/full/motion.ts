import type { createMix } from "./mix.js";
import { applyBuildMotion } from "./build-motion.js";
import { automation } from "./shared.js";

type Mix = ReturnType<typeof createMix>;
const hz = (value: number) => Math.log(value / 20) / Math.log(1000);
const formantHz = (value: number) => Math.log(value / 80) / Math.log(150);

function smoothCurve(points: Map<number, number>) {
  const sorted = [...points].sort(([a], [b]) => a - b);
  return automation.curve(
    sorted.map(([beat, value]) => ({ beat, value })),
    "smooth",
  );
}

/** Visceral S-curve sidechain pumping, dynamic chord/formant breathing, and turnaround echo throws. */
export function applyMotion(mix: Mix, hits: number[], chordAttacks: number[], kicks: number[]) {
  applyBuildMotion(mix.percussion);
  const ordered = [...new Set(hits)].sort((a, b) => a - b);
  for (const [bus, floor, crest] of [
    [mix.music, 0.03, 0.52],
    [mix.hall, 0.04, 0.5],
    [mix.shimmerVerb, 0.035, 0.5],
    [mix.echo, 0.06, 0.5],
  ] as const) {
    const points = new Map<number, number>([[0, 0.5]]);
    for (const [i, beat] of ordered.entries()) {
      const snare = beat % 4 === 2;
      const gap = (ordered[i + 1] ?? beat + 1) - beat;
      const recovery = Math.min(snare ? 0.62 : 0.44, gap - 0.02);
      if (recovery <= 0.08) continue;
      if (beat > 0.015) points.set(beat - 0.015, 0.5);
      points.set(beat, floor);
      points.set(beat + recovery * (snare ? 0.16 : 0.14), floor + 0.015);
      points.set(beat + recovery * 0.48, snare ? 0.22 : 0.26);
      points.set(beat + recovery, crest);
      if (gap > recovery + 0.12) points.set(beat + recovery + 0.08, 0.5);
    }
    for (const end of [96, 288]) {
      points.set(end - 1.25, 0.5);
      points.set(end - 0.92, 0);
      points.set(end - 0.015, 0);
    }
    bus.automate("level", smoothCurve(points));
  }

  const orderedKicks = [...new Set(kicks)].sort((a, b) => a - b);
  for (const [bus, floor] of [
    [mix.subBus, 0.025],
    [mix.lowBus, 0.055],
  ] as const) {
    const points = new Map<number, number>([[0, 0.5]]);
    for (const [i, beat] of orderedKicks.entries()) {
      const gap = (orderedKicks[i + 1] ?? beat + 1) - beat;
      const span = Math.min(0.28, gap - 0.02);
      if (span <= 0.06) continue;
      if (beat > 0.014) points.set(beat - 0.014, 0.5);
      points.set(beat, floor);
      points.set(beat + span * 0.24, floor + 0.01);
      points.set(beat + span * 0.6, 0.34);
      points.set(beat + span, 0.5);
    }
    bus.automate("level", smoothCurve(points));
  }

  const brightness = new Map<number, number>([[0, hz(8500)]]);
  const choirFormant = new Map<number, number>([[0, formantHz(980)]]);
  for (const beat of chordAttacks) {
    const open = beat >= 320 ? 15500 : beat >= 288 ? 13800 : 11800;
    brightness.set(beat, hz(open * 0.48));
    brightness.set(beat + 0.07, hz(open));
    brightness.set(beat + 0.44, hz(open * 0.74));
    const vowel = beat >= 320 ? 1550 : beat >= 288 ? 1380 : 1220;
    choirFormant.set(beat, formantHz(vowel * 0.78));
    choirFormant.set(beat + 0.12, formantHz(vowel));
    choirFormant.set(beat + 0.48, formantHz(vowel * 0.86));
  }
  mix.saw.automate("filter.cutoff", smoothCurve(brightness));
  mix.choir.automate("formant.center", smoothCurve(choirFormant));

  mix.growl.automate(
    "oscA.position",
    automation.polyline([
      { beat: 0, value: 0.24 },
      { beat: 96, value: 0.32 },
      { beat: 128, value: 0.48 },
      { beat: 160, value: 0.34 },
      { beat: 288, value: 0.46 },
      { beat: 320, value: 0.68 },
      { beat: 352, value: 0.38 },
    ]),
  );

  mix.air.automate(
    "filter.cutoff",
    automation.polyline([
      { beat: 0, value: hz(1400) },
      { beat: 32, value: hz(1500) },
      { beat: 94, value: hz(8400) },
      { beat: 96, value: hz(2800) },
      { beat: 160, value: hz(1150) },
      { beat: 224, value: hz(1900) },
      { beat: 286, value: hz(9800) },
      { beat: 288, value: hz(3400) },
      { beat: 352, value: hz(2500) },
      { beat: 416, value: hz(650) },
    ]),
  );

  mix.lift.automate(
    "filter.cutoff",
    automation.polyline([
      { beat: 0, value: hz(700) },
      { beat: 48, value: hz(750) },
      { beat: 94.5, value: hz(14500) },
      { beat: 96, value: hz(700) },
      { beat: 240, value: hz(750) },
      { beat: 286.5, value: hz(16000) },
      { beat: 288, value: hz(700) },
    ]),
  );

  const liftGain = new Map<number, number>([[0, 0.12]]);
  const padGain = new Map<number, number>([[0, 0.11]]);
  for (const end of [96, 288]) {
    liftGain.set(end - 2, 0.14);
    liftGain.set(end - 0.92, 0);
    liftGain.set(end, 0);
    liftGain.set(end + 0.02, 0.12);
    padGain.set(end - 2, 0.11);
    padGain.set(end - 0.92, 0);
    padGain.set(end, 0);
    padGain.set(end + 0.25, 0.11);
  }
  mix.lift.automate("level", smoothCurve(liftGain));
  mix.air.automate("level", smoothCurve(padGain));

  const throws = new Map<number, number>([[0, 0]]);
  for (const bar of [27, 31, 35, 39, 75, 79, 83, 87]) {
    const beat = bar * 4;
    throws.set(beat + 2.9, 0);
    throws.set(beat + 3.0, 0.62);
    throws.set(beat + 3.88, 0.62);
    throws.set(beat + 3.98, 0);
  }
  mix.leadBus.automate(`send.${mix.throws.id}.ratio`, smoothCurve(throws));
}
