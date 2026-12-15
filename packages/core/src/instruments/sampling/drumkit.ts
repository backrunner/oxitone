import {
  drumkitOptionsSchema,
  drumkitStateSchema,
  ErrorCode,
  OxitoneError,
  type DrumkitOptions,
  type DrumPadRole,
  type InstrumentRef,
} from "@oxitone/protocol";
import { Sample } from "../../arrangement/sample.js";
import { parseAuthoring } from "../../authoring-validation.js";

export type { DrumkitOptions, DrumPadRole } from "@oxitone/protocol";

export interface DrumPadRegion {
  sample: Sample;
  rootKey: number;
  keyRange?: [number, number];
  velocityRange?: [number, number];
  role?: DrumPadRole;
  gain?: number;
  pan?: number;
  tuneSemitones?: number;
  chokeGroup?: number;
}

const ROLE_GROUPS = ["kick", "snare", "hat", "tom", "cymbal", "perc"] as const;

function copyGroupNumbers(parameters: Record<string, number>, prefix: string, input: object | undefined): void {
  if (!input) return;
  for (const [key, value] of Object.entries(input)) {
    if (typeof value === "number") {
      parameters[`${prefix}.${key}`] = value;
    }
  }
}

/** Built-in sampled drum machine (`oxitone.drumkit@1.0.0`) with one-shot/gate trigger,
 * choke groups, per-pad pan/tuning, and per-role shaping macros. Samples remain Project resources.
 */
export function drumkit(regions: readonly DrumPadRegion[], options: DrumkitOptions = {}): InstrumentRef {
  if (
    !Array.isArray(regions) ||
    regions.length === 0 ||
    regions.length > 256 ||
    regions.some((r) => !(r?.sample instanceof Sample))
  ) {
    throw new OxitoneError(ErrorCode.InvalidProject, "drumkit requires 1–256 Sample regions");
  }
  const value = parseAuthoring(drumkitOptionsSchema, options, "drumkit");
  const sampleResourceKey = new Map<Sample, string>();
  const resources: Record<string, string> = {};
  const rawRegions = regions.map((r) => {
    let resource = sampleResourceKey.get(r.sample);
    if (!resource) {
      resource = `pad_${sampleResourceKey.size}`;
      sampleResourceKey.set(r.sample, resource);
      resources[resource] = r.sample.id;
    }
    return {
      resource,
      rootKey: r.rootKey,
      keyRange: r.keyRange ?? [r.rootKey, r.rootKey],
      velocityRange: r.velocityRange ?? [1, 127],
      role: r.role ?? "perc",
      gain: r.gain ?? 1,
      pan: r.pan ?? 0,
      tuneSemitones: r.tuneSemitones ?? 0,
      chokeGroup: r.chokeGroup ?? 0,
    };
  });

  const state = parseAuthoring(drumkitStateSchema, { version: 1, regions: rawRegions }, "drumkit.state");
  const cells = new Uint8Array(128 * 128);
  for (const r of state.regions) {
    const [low, high] = r.keyRange;
    const [soft, loud] = r.velocityRange;
    if (low > high || soft > loud) {
      throw new OxitoneError(ErrorCode.InvalidProject, "inverted drumkit region");
    }
    for (let key = low; key <= high; key++) {
      for (let vel = soft; vel <= loud; vel++) {
        const index = key * 128 + vel;
        if (cells[index]) {
          throw new OxitoneError(ErrorCode.InvalidProject, "overlapping drumkit key/velocity regions");
        }
        cells[index] = 1;
      }
    }
  }

  const parameters: Record<string, number> = {};
  if (value.playMode !== undefined) {
    parameters.playMode = value.playMode === "gate" ? 1 : 0;
  }
  for (const key of ["transpose", "decay", "attack", "tone", "velocitySensitivity", "level", "pan"] as const) {
    if (value[key] !== undefined) {
      parameters[key] = value[key];
    }
  }
  for (const role of ROLE_GROUPS) {
    copyGroupNumbers(parameters, role, value[role]);
  }

  return {
    pluginId: "oxitone.drumkit",
    pluginVersion: "1.0.0",
    parameters,
    state,
    resources,
  };
}
