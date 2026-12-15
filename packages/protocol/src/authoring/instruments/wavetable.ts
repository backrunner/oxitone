import { z } from "zod";
import { lfoShape, range } from "./parameters.js";
import { curvedEnvelopeSchema, drawnLfoSchema, modulationRouteSchema } from "./modulation.js";
import { performanceSchema, secondWarpSchema, spectrumSchema, synthSourceSchema } from "./performance.js";

const wave = z.enum(["sine", "saw", "square", "triangle", "organ", "glass"]);
export const wavetableBanks = [
  "pair",
  "analog",
  "digital",
  "vowel",
  "pwm",
  "fmMetallic",
  "hardSync",
  "acidReso",
  "growl",
  "supersawCluster",
  "glassBell",
  "organDrawbar",
  "foldSine",
  "feltTine",
  "reedStack",
  "clavWire",
  "woodPipe",
  "velvetSub",
  "hollowTube",
  "ironComb",
  "snarl",
  "laserSync",
  "pinBell",
  "nylonPick",
  "brassFan",
  "silkString",
  "airChoir",
  "prism",
  "bitStair",
] as const;
export type WavetableBank = (typeof wavetableBanks)[number];

export const oscillatorOptionsSchema = z
  .strictObject({
    wave: wave.optional(),
    morphTo: wave.optional(),
    position: range(0, 1).optional(),
    phase: range(0, 1).optional(),
    phaseSpread: range(0, 1).optional(),
    pitch: range(-24, 24).optional(),
    unison: range(1, 16).int().optional(),
    octave: range(-4, 4).int().optional(),
    level: range(0, 1).optional(),
    detune: range(0, 100).optional(),
    spread: range(0, 1).optional(),
    bank: z.enum(wavetableBanks).optional(),
    warpMode: z.enum(["off", "bend", "asymmetric", "sync"]).optional(),
    warp: range(0, 1).optional(),
    warp2: secondWarpSchema.optional(),
    spectralWarp: spectrumSchema.optional(),
    source: synthSourceSchema.optional(),
    /** Single-cycle PCM frames replace the pair at bank 0. */
    frames: z
      .array(z.array(range(-1, 1)).min(32).max(2048))
      .min(1)
      .max(16)
      .optional(),
  })
  .refine((o) => !(o.frames && o.source), "Choose frames or one PCM source")
  .refine(
    (o) => !(o.source || o.spectralWarp) || !o.bank || o.bank === "pair",
    "Audio and spectrum processing require the pair bank",
  )
  .refine(
    (o) =>
      !o.source ||
      o.source.mode === "extract" ||
      (!o.warp2 && (!o.warpMode || o.warpMode === "off") && !o.warp && !o.spectralWarp),
    "Phase and spectrum warps require a cycle source",
  );
export type OscillatorOptions = z.infer<typeof oscillatorOptionsSchema>;
export const wavetableOptionsSchema = z.strictObject({
  oscA: oscillatorOptionsSchema.optional(),
  oscB: oscillatorOptionsSchema.optional(),
  oscC: oscillatorOptionsSchema.optional(),
  performance: performanceSchema.optional(),
  oversampling: z.union([z.literal(1), z.literal(2), z.literal(4)]).optional(),
  mix: range(0, 1).optional(),
  filter: z
    .strictObject({
      type: z.enum(["lowpass", "highpass", "bandpass", "off"]).optional(),
      cutoff: range(20, 20000).optional(),
      resonance: range(0, 1).optional(),
    })
    .optional(),
  filterEnvelope: curvedEnvelopeSchema.extend({ amount: range(-48, 48).optional() }).optional(),
  filter2: z
    .strictObject({
      routing: z.enum(["off", "serial", "parallel", "split"]).optional(),
      type: z.enum(["lowpass", "highpass", "bandpass"]).optional(),
      cutoff: range(20, 20000).optional(),
      resonance: range(0, 1).optional(),
      mix: range(0, 1).optional(),
    })
    .optional(),
  amp: curvedEnvelopeSchema.optional(),
  voiceMode: z.enum(["poly", "mono", "legato"]).optional(),
  sub: z
    .strictObject({
      level: range(0, 1).optional(),
      octave: range(-4, 4).int().optional(),
      wave: z.enum(["sine", "triangle", "saw", "square", "pulse", "rounded"]).optional(),
    })
    .optional(),
  noise: z.strictObject({ level: range(0, 1).optional() }).optional(),
  lfo: z
    .strictObject({
      shape: lfoShape.optional(),
      rateHz: range(0.01, 30).optional(),
      phase: range(0, 1).optional(),
      pitch: range(-12, 12).optional(),
      cutoff: range(-48, 48).optional(),
      positionA: range(-1, 1).optional(),
      positionB: range(-1, 1).optional(),
      level: range(0, 1).optional(),
    })
    .optional(),
  lfo2: z
    .strictObject({
      shape: lfoShape.optional(),
      rateHz: range(0.01, 30).optional(),
      phase: range(0, 1).optional(),
    })
    .optional(),
  modEnvelope: curvedEnvelopeSchema.optional(),
  lfo3: drawnLfoSchema.optional(),
  lfo4: drawnLfoSchema.optional(),
  fm: range(0, 1).optional(),
  ring: range(0, 1).optional(),
  macros: z.array(range(0, 1)).max(4).optional(),
  modulation: z.array(modulationRouteSchema).max(16).optional(),
  glide: range(0, 2).optional(),
  level: range(0, 2).optional(),
  pan: range(-1, 1).optional(),
});
export type WavetableOptions = z.infer<typeof wavetableOptionsSchema>;
