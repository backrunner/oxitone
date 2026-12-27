/**
 * Resampled growl cycles. Each table renders one FM voice into sixteen single cycles and moves a set
 * of vocal formants through them, the way a producer bounces a growl and loads it back as a wavetable.
 * Phases stay fixed from frame to frame, so scanning the position moves only the mouth.
 */
const SIZE = 512;
const FRAMES = 16;
const HARMONICS = 200;

/** Formant centre and width in harmonics of the played note, and its gain. */
type Formant = readonly [center: number, width: number, gain: number];

interface TableDesign {
  /** Time-domain source of one cycle. `phase` runs 0…2π and `t` runs 0…1 over the table. */
  source: (phase: number, t: number) => number;
  formants: (t: number) => readonly Formant[];
  /** Level left between the formants. A small floor keeps the teeth of the source audible. */
  floor: number;
  /** Exponent of the final spectral tilt. Positive values brighten. */
  tilt: number;
  /** Waveshaper drive applied after the formants, as a hot resampling pass would. */
  drive: number;
}

const TAU = Math.PI * 2;
const COS = Float64Array.from({ length: SIZE }, (_, i) => Math.cos((TAU * i) / SIZE));
const SIN = Float64Array.from({ length: SIZE }, (_, i) => Math.sin((TAU * i) / SIZE));

function render({ source, formants, floor, tilt, drive }: TableDesign): number[][] {
  return Array.from({ length: FRAMES }, (_, frame) => {
    const t = frame / (FRAMES - 1);
    const input = Float64Array.from({ length: SIZE }, (_, i) => source((TAU * i) / SIZE, t));
    const mouth = formants(t);
    const cycle = new Float64Array(SIZE);
    for (let h = 1; h <= HARMONICS; h++) {
      let re = 0,
        im = 0;
      for (let i = 0; i < SIZE; i++) {
        re += input[i]! * COS[(h * i) % SIZE]!;
        im += input[i]! * SIN[(h * i) % SIZE]!;
      }
      const opening = mouth.reduce(
        (sum, [center, width, gain]) => sum + gain * Math.exp(-(((h - center) / width) ** 2)),
        floor,
      );
      const gain = (opening * h ** tilt * 2) / SIZE;
      for (let i = 0; i < SIZE; i++) cycle[i]! += gain * (re * COS[(h * i) % SIZE]! + im * SIN[(h * i) % SIZE]!);
    }
    const rms = Math.sqrt(cycle.reduce((sum, x) => sum + x * x, 0) / SIZE);
    // Every frame enters the shaper at the same level, so a closed mouth is not a quiet one.
    const shaped = cycle.map((x) => Math.tanh((x / rms) * drive));
    const peak = shaped.reduce((max, x) => Math.max(max, Math.abs(x)), 0);
    return Array.from(shaped, (x) => Math.round((x / peak) * 0.98 * 1e4) / 1e4);
  });
}

const mix = (from: number, to: number, t: number) => from + (to - from) * t;

/** "Yaw–yoi": the first formant opens from "oo" to "ah" while the second climbs to "ee". */
export const mawTable = () =>
  render({
    source: (p, t) => Math.sin(p + (2.2 + 2.6 * t) * Math.sin(2 * p) + 1.1 * Math.sin(3 * p + 0.7)),
    formants: (t) => [
      [1.5 + 5.5 * Math.sin(Math.PI * Math.min(1, t * 1.15)) ** 1.3, 1.7, 1],
      [mix(7, 25, t ** 1.4), 2.6, 0.9],
      [mix(34, 46, t), 5, 0.5],
    ],
    floor: 0.07,
    tilt: 0.42,
    drive: 1.5,
  });

/** A scream. Hard-sync teeth under two narrow peaks that cross as the table opens. */
export const razorTable = () =>
  render({
    source: (p, t) => {
      const ratio = 1.5 + 4.5 * t;
      const slave = ((p / TAU) * ratio) % 1;
      return (2 * slave - 1) * (1 - 0.35 * (p / TAU)) + 0.5 * Math.sin(p + 3 * Math.sin(p));
    },
    formants: (t) => [
      [mix(2, 9, t), 1.3, 1],
      [mix(14, 5, t), 1.6, 0.85],
      [mix(18, 30, t), 4, 0.45],
    ],
    floor: 0.14,
    tilt: 0.3,
    drive: 1.9,
  });

/** Metal. Reflected combs from a high FM ratio, closing toward a hollow tube. */
export const pistonTable = () =>
  render({
    source: (p, t) => Math.sin(p + (4.6 - 3 * t) * Math.sin(5 * p)) + 0.6 * Math.sin(2 * p + 2.4 * Math.sin(7 * p)),
    formants: (t) => [
      [mix(16, 3, t), 2.4, 1],
      [mix(31, 11, t), 3, 0.8],
    ],
    floor: 0.16,
    tilt: 0.24,
    drive: 1.6,
  });
