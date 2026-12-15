import { z } from "zod";
import { range } from "./parameters.js";

const unipolar = range(0, 1);
const bipolar = range(-1, 1);
const audio = {
  pcm: z.array(bipolar).min(256).max(65536),
  sampleRate: range(8000, 192000).int(),
};
const rootHz = range(20, 4000);
export const synthSourceSchema = z.discriminatedUnion("mode", [
  z.strictObject({
    ...audio,
    mode: z.literal("extract"),
    rootHz: rootHz.optional(),
    count: range(1, 16).int().optional(),
  }),
  z.strictObject({ ...audio, mode: z.literal("spectral"), rootHz, speed: range(-4, 4).optional() }),
  z.strictObject({
    ...audio,
    mode: z.literal("granular"),
    rootHz,
    speed: range(-4, 4).optional(),
    grainMs: range(5, 250).optional(),
  }),
]);

export const secondWarpSchema = z.strictObject({
  mode: z.enum(["bend", "asymmetric", "sync"]),
  amount: unipolar,
});

export const spectrumSchema = z.strictObject({
  stretch: range(0.25, 4),
  tilt: range(-1, 1).optional(),
});

const bus = z.strictObject({
  sends: z.tuple([unipolar, unipolar, unipolar, unipolar]),
  gain: range(0, 2).optional(),
  drive: unipolar.optional(),
  width: range(0, 2).optional(),
  pan: bipolar.optional(),
});
const step = z.strictObject({
  semitones: range(-48, 48).int(),
  gate: range(0.01, 1),
  velocity: unipolar,
});
const arp = z.strictObject({
  order: z.enum(["up", "down", "bounce", "played", "root"]),
  stepBeats: range(1 / 64, 16),
  octaves: range(1, 4).int().optional(),
  steps: z.array(step).min(1).max(64).optional(),
});
const stereo = z.strictObject({
  left: z.array(unipolar).min(2).max(32),
  right: z.array(unipolar).min(2).max(32),
});
const insertMacro = z.strictObject({
  macro: range(1, 4).int(),
  slot: range(0, 63).int(),
  parameter: z.string().min(1).max(128),
  from: z.number().finite(),
  to: z.number().finite(),
});
export const performanceSchema = z.strictObject({
  arp: arp.optional(),
  buses: z.tuple([bus, bus]).optional(),
  stereo: stereo.optional(),
  keyRatio: range(1 / 128, 16).optional(),
  wideUnison: z.boolean().optional(),
  bendRange: range(0, 96).optional(),
  insertMacros: z
    .array(insertMacro)
    .min(1)
    .max(16)
    .refine(
      (items) => new Set(items.map((item) => `${item.slot}:${item.parameter}`)).size === items.length,
      "duplicate insertMacros target (slot, parameter)",
    )
    .optional(),
});
