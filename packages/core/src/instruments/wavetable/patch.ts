import type { EffectRef, WavetableOptions } from "@oxitone/protocol";
import { effect } from "../../channels/effects.js";
import type { SynthPresetSummary, WavetableGenre } from "../preset-summary.js";
import type { WavetablePresetEntry, WavetablePresetId } from "./preset-types.js";
import type { WavetablePackageId } from "./packages.js";

type Route = NonNullable<WavetableOptions["modulation"]>[number];
type Assignment = [label: string, target: Route["target"], depth: number];

interface Design {
  name: string;
  category: SynthPresetSummary["category"];
  description: string;
  level: number;
  knobs: [Assignment, Assignment, Assignment, Assignment];
  synth: WavetableOptions;
  effects: () => EffectRef[];
}

/** Keep the labels in the same order as their physical controls. */
export function collection(genre: WavetableGenre, packageId?: WavetablePackageId) {
  return (id: WavetablePresetId, design: Design): WavetablePresetEntry => {
    const { name, category, description, level, knobs, synth, effects } = design;
    const sources = ["macro1", "macro2", "macro3", "macro4"] as const;
    return {
      summary: {
        id,
        name,
        genre,
        category,
        ...(packageId && { packageId }),
        description,
        macroNames: [knobs[0][0], knobs[1][0], knobs[2][0], knobs[3][0]],
      },
      level,
      options: {
        ...synth,
        modulation: [
          ...(synth.modulation ?? []),
          ...knobs.map(([, target, amount], i): Route => ({ source: sources[i]!, target, amount })),
        ],
      },
      effects,
    };
  };
}

export function space(seconds: number, mix: number, lowpassHz = 7200) {
  return effect(
    "reverb",
    { decaySeconds: seconds, predelayMs: 19, damping: 0.52, highpassHz: 260, lowpassHz, ducking: 0.34 },
    { mix },
  );
}

export function echo(timeBeats: number, mix: number, feedback = 0.32) {
  return effect(
    "delay",
    { timeBeats, feedback, pingPong: 1, highpassHz: 285, feedbackFilterHz: 4150, ducking: 0.48 },
    { mix },
  );
}

export function ensemble(rateHz: number, mix: number) {
  return effect("chorus", { rateHz, depth: 0.38, delayMs: 13, highpassHz: 210, width: 1.35 }, { mix });
}

export function reel(wow: number, toneHz: number) {
  return effect("tape", { wow, flutter: wow * 0.45, driveDb: 3, outputDb: -2, toneHz });
}

export function pressure(driveDb: number, mode: 0 | 1 | 2 | 3 = 0) {
  return effect("distortion", { mode, driveDb, outputDb: -driveDb * 0.64, toneHz: 8300 }, { mix: 0.65 });
}

export function bassRack(depth: number) {
  return [
    effect("multibandDynamics", { depth, upwardDb: 7, downwardRatio: 3.2, lowHz: 165, highHz: 2700 }),
    effect("spreader", { bassMonoHz: 155, width: 1.14, amount: 0.42 }),
  ];
}
