import { pluginConfig } from "@oxitone/core";
import {
  canonicalEncode,
  ErrorCode,
  OxitoneError,
  type ConfigurationEdit,
  type ConfigurationSite,
  type EffectRef,
  type InstrumentRef,
  type ProjectEdit,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { FALLBACK_AUTOMATION_PREFIX, FALLBACK_CONFIG_PREFIX } from "../document/project-fallback-sites.js";
import { appendProjectEdit } from "./project-edit-writer.js";

export interface FallbackConfigurationTarget {
  readonly ownerKind: "channel" | "bus";
  readonly ownerIndex: number;
  readonly slot?: number;
  readonly kind: "instrument" | "effect";
  readonly config: InstrumentRef | EffectRef;
  readonly usage: ConfigurationSite["usages"][number];
}

export function resolveFallbackConfigurationTarget(
  before: ProjectEvaluation,
  rawHandle: string,
  usage?: string,
): FallbackConfigurationTarget | undefined {
  if (!rawHandle.startsWith(FALLBACK_CONFIG_PREFIX)) return undefined;
  const targetHandle = rawHandle.slice(FALLBACK_CONFIG_PREFIX.length);
  if (usage && usage !== targetHandle) {
    throw new OxitoneError(ErrorCode.EditScopeConflict, "source boundary does not isolate this plugin use");
  }
  const snapshot = before.frame.snapshot;
  for (const channel of snapshot.channels) {
    const ownerIndex = before.arrangementOrder.channels.indexOf(channel.id);
    if (ownerIndex < 0) continue;
    const instHandle = channel.instrument.instanceId ?? `${channel.id}:instrument`;
    if (instHandle === targetHandle) {
      return {
        ownerKind: "channel",
        ownerIndex,
        kind: "instrument",
        config: channel.instrument,
        usage: {
          handle: instHandle,
          owner: channel.id,
          label: channel.name ?? channel.id,
          kind: "instrument",
          index: 0,
        },
      };
    }
    for (let slot = 0; slot < (channel.effectChain ?? []).length; slot++) {
      const effect = channel.effectChain![slot]!;
      const fxHandle = effect.instanceId ?? `${channel.id}:effect:${slot}`;
      if (fxHandle === targetHandle) {
        return {
          ownerKind: "channel",
          ownerIndex,
          slot,
          kind: "effect",
          config: effect,
          usage: {
            handle: fxHandle,
            owner: channel.id,
            label: channel.name ?? channel.id,
            kind: "channelInsert",
            index: slot,
          },
        };
      }
    }
  }
  for (const bus of snapshot.mixerChannels) {
    const ownerIndex = before.arrangementOrder.mixerChannels.indexOf(bus.id);
    if (ownerIndex < 0) continue;
    for (let slot = 0; slot < (bus.inserts ?? []).length; slot++) {
      const effect = bus.inserts![slot]!;
      const fxHandle = effect.instanceId ?? `${bus.id}:effect:${slot}`;
      if (fxHandle === targetHandle) {
        return {
          ownerKind: "bus",
          ownerIndex,
          slot,
          kind: "effect",
          config: effect,
          usage: { handle: fxHandle, owner: bus.id, label: bus.name ?? bus.id, kind: "busInsert", index: slot },
        };
      }
    }
  }
  return undefined;
}

export function writeFallbackConfigurationCandidate(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  rawHandle: string,
  edit: ConfigurationEdit,
  usage?: string,
) {
  const found = resolveFallbackConfigurationTarget(before, rawHandle, usage);
  if (!found) return undefined;
  const original = pluginConfig(found.kind, found.config);
  const config = (
    edit.kind === "parameters" ? original.withParameters(edit.values) : original.withHost(edit.values)
  ).toSpec();
  const { instanceId: _, ...beforeConfig } = found.config;
  if (canonicalEncode(config) === canonicalEncode(beforeConfig)) {
    return { files: new Map(files), usages: [found.usage], config, unchanged: true };
  }
  const projectEdit: ProjectEdit = {
    kind: "pluginParameters",
    owner: found.ownerKind,
    index: found.ownerIndex,
    ...(found.slot === undefined ? {} : { slot: found.slot }),
    ...(edit.kind === "parameters" ? { parameters: edit.values } : { host: edit.values }),
  };
  return {
    files: appendProjectEdit(before, files, "configure", projectEdit).files,
    usages: [found.usage],
    config,
    unchanged: false,
  };
}

export function fallbackAutomationLane(rawHandle: string | undefined): string | undefined {
  return rawHandle?.startsWith(FALLBACK_AUTOMATION_PREFIX)
    ? rawHandle.slice(FALLBACK_AUTOMATION_PREFIX.length)
    : undefined;
}
