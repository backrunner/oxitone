import { AutomationSource, pluginConfig } from "@oxitone/core";
import {
  canonicalEncode,
  ErrorCode,
  OxitoneError,
  type AutomationRangeEdit,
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

export function writeFallbackAutomationCandidate(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  rawHandle: string,
  edit: AutomationRangeEdit,
  lane?: string,
  clipId?: string,
) {
  if (!rawHandle.startsWith(FALLBACK_AUTOMATION_PREFIX)) return undefined;
  const laneId = rawHandle.slice(FALLBACK_AUTOMATION_PREFIX.length);
  if (lane && lane !== laneId) {
    throw new OxitoneError(ErrorCode.EditScopeConflict, "source boundary does not isolate this lane");
  }
  const target = before.frame.snapshot.automation.find((item) => item.id === laneId);
  const laneIndex = before.arrangementOrder.automation.indexOf(laneId);
  if (!target || laneIndex < 0) return undefined;
  let sourceEdit = edit;
  let detachClipIndex: number | undefined;
  if (clipId !== undefined) {
    const clip = before.frame.snapshot.automationClips?.find((item) => item.id === clipId);
    if (!clip || clip.laneId !== laneId) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip is not part of this source site");
    }
    const start = Number(clip.startBeat.numerator) / Number(clip.startBeat.denominator);
    const duration =
      clip.durationBeats === undefined
        ? 0
        : Number(clip.durationBeats.numerator) / Number(clip.durationBeats.denominator);
    if (edit.start < start || edit.end > start + duration) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "automation edit falls outside the selected clip");
    }
    sourceEdit = { ...edit, start: edit.start - start, end: edit.end - start };
    const siblings = (before.frame.snapshot.automationClips ?? []).filter(
      (item) => item.laneId === laneId && item.enabled !== false,
    );
    if (siblings.length > 1) {
      const clipIndex = before.arrangementOrder.automationClips.indexOf(clipId);
      if (clipIndex < 0) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip order missing");
      detachClipIndex = clipIndex;
    }
  }
  if (detachClipIndex !== undefined) {
    const projectEdit: ProjectEdit = {
      kind: "automationRange",
      index: laneIndex,
      clip: detachClipIndex,
      edit: sourceEdit,
    };
    return { projectEdit };
  }
  const range = {
    start: sourceEdit.start,
    end: sourceEdit.end,
    ...(sourceEdit.fadeBeats === undefined ? {} : { fadeBeats: sourceEdit.fadeBeats }),
  };
  const source = new AutomationSource(target.source).replaceRange(range, sourceEdit.points).toSpec();
  const projectEdit: ProjectEdit = { kind: "automationRange", index: laneIndex, edit: sourceEdit };
  return {
    files: appendProjectEdit(before, files, "configure", projectEdit).files,
    lanes: [laneId],
    source,
  };
}
