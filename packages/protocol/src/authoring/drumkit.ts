import { z } from "zod";

const key = z.number().int().min(0).max(127);
const velocity = z.number().int().min(1).max(127);
const range = (min: number, max: number) => z.number().finite().min(min).max(max);

export const drumPadRoles = ["kick", "snare", "hat", "tom", "cymbal", "perc"] as const;
export type DrumPadRole = (typeof drumPadRoles)[number];

export const drumkitStateSchema = z.strictObject({
  version: z.literal(1),
  regions: z
    .array(
      z.strictObject({
        resource: z.string().min(1).max(128),
        rootKey: key,
        keyRange: z.tuple([key, key]),
        velocityRange: z.tuple([velocity, velocity]),
        role: z.enum(drumPadRoles).default("perc"),
        gain: range(0, 4).default(1),
        pan: range(-1, 1).default(0),
        tuneSemitones: range(-24, 24).default(0),
        chokeGroup: z.number().int().min(0).max(16).default(0),
      }),
    )
    .min(1)
    .max(256),
});

export const drumkitOptionsSchema = z.strictObject({
  playMode: z.enum(["oneshot", "gate"]).optional(),
  transpose: range(-24, 24).optional(),
  decay: range(0.05, 1).optional(),
  attack: range(0, 0.05).optional(),
  tone: range(-1, 1).optional(),
  velocitySensitivity: range(0, 1).optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
  kick: z
    .strictObject({
      level: range(0, 2).optional(),
      tune: range(-12, 12).optional(),
      decay: range(0.05, 1).optional(),
    })
    .optional(),
  snare: z
    .strictObject({
      level: range(0, 2).optional(),
      tune: range(-12, 12).optional(),
      decay: range(0.05, 1).optional(),
    })
    .optional(),
  hat: z
    .strictObject({
      level: range(0, 2).optional(),
      tune: range(-12, 12).optional(),
      decay: range(0.05, 1).optional(),
    })
    .optional(),
  tom: z
    .strictObject({
      level: range(0, 2).optional(),
      tune: range(-12, 12).optional(),
    })
    .optional(),
  cymbal: z
    .strictObject({
      level: range(0, 2).optional(),
      decay: range(0.05, 1).optional(),
    })
    .optional(),
  perc: z
    .strictObject({
      level: range(0, 2).optional(),
    })
    .optional(),
});

export type DrumkitState = z.infer<typeof drumkitStateSchema>;
export type DrumkitOptions = z.infer<typeof drumkitOptionsSchema>;
