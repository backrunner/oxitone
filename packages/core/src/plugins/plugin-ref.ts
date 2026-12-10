import { ErrorCode, OxitoneError, type EffectRef, type InstrumentRef } from "@oxitone/protocol";
import { PluginConfig } from "./plugin-config.js";

/**
 * Module-augmentation registry populated by generated `.oxitone/plugins.d.ts`
 * or an OXP package's `types/index.d.ts`.
 *
 * Example:
 * ```ts
 * declare module "@oxitone/core" {
 *   interface OxitonePluginTypes {
 *     "vendor.synth": {
 *       kind: "instrument";
 *       version: "1.0.0";
 *       params: { cutoff?: number; resonance?: number };
 *     };
 *   }
 * }
 * ```
 */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type
export interface OxitonePluginTypes {}

export interface PluginCallOptions {
  kind?: "instrument" | "effect" | undefined;
  version?: string | undefined;
  resources?: Record<string, string> | undefined;
  state?: unknown;
  mix?: number | undefined;
  bypass?: boolean | undefined;
}

type PluginTypeEntry<Id extends string> = Id extends keyof OxitonePluginTypes
  ? OxitonePluginTypes[Id]
  : {
      kind: "instrument" | "effect";
      version: string;
      params: Record<string, number>;
      resources?: Record<string, string>;
    };

function parsePluginSpec(
  spec: string | { id: string; version?: string | undefined; kind?: "instrument" | "effect" | undefined },
): { pluginId: string; pluginVersion?: string | undefined; kind?: "instrument" | "effect" | undefined } {
  if (typeof spec === "object" && spec !== null) {
    return { pluginId: spec.id, pluginVersion: spec.version, kind: spec.kind };
  }
  const at = spec.lastIndexOf("@");
  if (at > 0 && at < spec.length - 1) {
    return { pluginId: spec.slice(0, at), pluginVersion: spec.slice(at + 1) };
  }
  return { pluginId: spec };
}

/**
 * Build a declarative, platform-independent `PluginConfig` referencing any
 * built-in or `.oxp` plugin without embedding library paths or manifests in code.
 */
export function plugin<Id extends keyof OxitonePluginTypes & string>(
  spec: Id,
  parameters?: Partial<PluginTypeEntry<Id>["params"]>,
  options?: PluginCallOptions,
): PluginConfig;
export function plugin(
  spec: string | { id: string; version?: string; kind?: "instrument" | "effect" },
  parameters?: Record<string, number>,
  options?: PluginCallOptions,
): PluginConfig;
export function plugin(
  spec: string | { id: string; version?: string; kind?: "instrument" | "effect" },
  parameters: Record<string, number | undefined> = {},
  options: PluginCallOptions = {},
): PluginConfig {
  const parsed = parsePluginSpec(spec);
  if (!parsed.pluginId) {
    throw new OxitoneError(ErrorCode.InvalidProject, "plugin ID must be non-empty");
  }
  const kind =
    options.kind ??
    parsed.kind ??
    (options.mix !== undefined || options.bypass !== undefined ? "effect" : "instrument");
  const cleanParams: Record<string, number> = {};
  for (const [k, v] of Object.entries(parameters)) {
    if (v !== undefined) cleanParams[k] = v;
  }
  const base = {
    pluginId: parsed.pluginId,
    pluginVersion: options.version ?? parsed.pluginVersion ?? "1.0.0",
    parameters: cleanParams,
    ...(options.resources ? { resources: options.resources } : {}),
    ...(options.state !== undefined ? { state: options.state } : {}),
  };
  if (kind === "effect") {
    const effectRef: EffectRef = {
      ...base,
      ...(options.mix !== undefined ? { mix: options.mix } : {}),
      ...(options.bypass !== undefined ? { bypass: options.bypass } : {}),
    };
    return new PluginConfig("effect", effectRef);
  }
  const instrumentRef: InstrumentRef = base;
  return new PluginConfig("instrument", instrumentRef);
}

/** Build a declarative instrument `PluginConfig` referencing any built-in or `.oxp` instrument. */
export function instrumentPlugin<Id extends keyof OxitonePluginTypes & string>(
  spec: Id,
  parameters?: Partial<PluginTypeEntry<Id>["params"]>,
  options?: Omit<PluginCallOptions, "kind" | "mix" | "bypass">,
): PluginConfig;
export function instrumentPlugin(
  spec: string | { id: string; version?: string },
  parameters?: Record<string, number>,
  options?: Omit<PluginCallOptions, "kind" | "mix" | "bypass">,
): PluginConfig;
export function instrumentPlugin(
  spec: string | { id: string; version?: string },
  parameters: Record<string, number | undefined> = {},
  options: Omit<PluginCallOptions, "kind" | "mix" | "bypass"> = {},
): PluginConfig {
  return plugin(spec, parameters as Record<string, number>, { ...options, kind: "instrument" });
}

/** Build a declarative effect `PluginConfig` referencing any built-in or `.oxp` effect (supports `.withHost()`). */
export function effectPlugin<Id extends keyof OxitonePluginTypes & string>(
  spec: Id,
  parameters?: Partial<PluginTypeEntry<Id>["params"]>,
  options?: Omit<PluginCallOptions, "kind">,
): PluginConfig;
export function effectPlugin(
  spec: string | { id: string; version?: string },
  parameters?: Record<string, number>,
  options?: Omit<PluginCallOptions, "kind">,
): PluginConfig;
export function effectPlugin(
  spec: string | { id: string; version?: string },
  parameters: Record<string, number | undefined> = {},
  options: Omit<PluginCallOptions, "kind"> = {},
): PluginConfig {
  return plugin(spec, parameters as Record<string, number>, { ...options, kind: "effect" });
}
