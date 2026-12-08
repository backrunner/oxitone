import { Pattern } from "@oxitone/core";
import { DOCUMENT_LIMITS, type AutomationSite, type ConfigurationSite, type PatternSite } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { trySelectProjectSite } from "../editing/project-site.js";
import type { SourceSite } from "../plugins/project-instrument.js";

export const FALLBACK_PATTERN_PREFIX = "project:pattern:";
export const FALLBACK_PATTERN_CLIP_PREFIX = "project:pattern-clip:";
export const FALLBACK_CONFIG_PREFIX = "project:config:";
export const FALLBACK_AUTOMATION_PREFIX = "project:automation:";

/** Synthesize project-bound PatternSites for leaf patterns/clips not isolated by an AST site. */
export function fallbackPatternSites(
  accepted: ProjectEvaluation,
  existing: readonly PatternSite[],
  handle: (site: { handle: string }) => string,
): PatternSite[] {
  const projectSite = trySelectProjectSite(accepted);
  if (!projectSite) return [];
  const snapshot = accepted.frame.snapshot;
  const result: PatternSite[] = [];
  const remaining = () => DOCUMENT_LIMITS.sites - existing.length - result.length;

  for (const pattern of snapshot.patterns) {
    if (remaining() <= 0) break;
    if (pattern.parts && pattern.parts.length > 0) continue;
    const rawSource = accepted.patternSources[pattern.id];
    if (!rawSource) continue;
    const clips = snapshot.patternClips.filter((clip) => clip.patternId === pattern.id).map((clip) => clip.id);
    const partRefs = snapshot.patternClips.filter((clip) =>
      snapshot.patterns
        .find((candidate) => candidate.id === clip.patternId)
        ?.parts?.some((part) => part.patternId === pattern.id),
    ).length;
    const references = clips.length + partRefs;
    const hasDef = existing.some(
      (site) =>
        site.patternId === pattern.id &&
        (site.scope === "definition" || (references <= 1 && site.references === references)),
    );
    const missingClips =
      references > 1
        ? clips.filter(
            (clipId) =>
              !existing.some(
                (site) =>
                  site.patternId === pattern.id &&
                  site.scope === "reference" &&
                  site.placements.length === 1 &&
                  site.placements[0] === clipId,
              ),
          )
        : [];
    if (hasDef && missingClips.length === 0) continue;
    const parsed = Pattern.fromSource(rawSource);
    const outputs = parsed.outputs.map((output) => ({
      note: { ...output.note, tags: output.note.tags ? [...output.note.tags] : undefined },
      select: output.select,
    }));
    const base = {
      fileName: projectSite.fileName,
      start: projectSite.anchor.start,
      end: projectSite.anchor.end,
      expression: projectSite.anchor.expression,
      label: pattern.name ?? "pattern",
      patternId: pattern.id,
      invocations: 1,
      references,
      outputs,
    };
    if (!hasDef && remaining() > 0) {
      result.push({
        ...base,
        handle: handle({ handle: `${FALLBACK_PATTERN_PREFIX}${pattern.id}` }),
        scope: "definition",
        placements: clips,
      });
    }
    for (const clipId of missingClips) {
      if (remaining() <= 0) break;
      result.push({
        ...base,
        handle: handle({ handle: `${FALLBACK_PATTERN_CLIP_PREFIX}${clipId}` }),
        scope: "reference",
        placements: [clipId],
      });
    }
  }
  return result;
}

/** Synthesize project-bound ConfigurationSites for plugin instances without an isolated AST site. */
export function fallbackConfigurationSites(
  accepted: ProjectEvaluation,
  existing: readonly ConfigurationSite[],
  handle: (site: { handle: string }) => string,
): ConfigurationSite[] {
  const projectSite = trySelectProjectSite(accepted);
  if (!projectSite) return [];
  const covered = new Set<string>();
  for (const site of existing) {
    if (site.usages.length === 1) covered.add(site.usages[0]!.handle);
  }
  const snapshot = accepted.frame.snapshot;
  const result: ConfigurationSite[] = [];
  const push = (
    kind: "instrument" | "effect",
    usage: ConfigurationSite["usages"][number],
    ref: ConfigurationSite["config"],
  ) => {
    if (covered.has(usage.handle) || existing.length + result.length >= DOCUMENT_LIMITS.sites) return;
    const { instanceId: _, ...config } = ref;
    result.push({
      handle: handle({ handle: `${FALLBACK_CONFIG_PREFIX}${usage.handle}` }),
      fileName: projectSite.fileName,
      expression: projectSite.anchor.expression,
      label: usage.label,
      scope: "reference",
      kind,
      config,
      usages: [usage],
    });
  };
  for (const channel of snapshot.channels) {
    push(
      "instrument",
      {
        handle: channel.instrument.instanceId ?? `${channel.id}:instrument`,
        owner: channel.id,
        label: channel.name ?? channel.id,
        kind: "instrument",
        index: 0,
      },
      channel.instrument,
    );
    (channel.effectChain ?? []).forEach((effect, index) => {
      push(
        "effect",
        {
          handle: effect.instanceId ?? `${channel.id}:effect:${index}`,
          owner: channel.id,
          label: channel.name ?? channel.id,
          kind: "channelInsert",
          index,
        },
        effect,
      );
    });
  }
  for (const bus of snapshot.mixerChannels) {
    (bus.inserts ?? []).forEach((effect, index) => {
      push(
        "effect",
        {
          handle: effect.instanceId ?? `${bus.id}:effect:${index}`,
          owner: bus.id,
          label: bus.name ?? bus.id,
          kind: "busInsert",
          index,
        },
        effect,
      );
    });
  }
  return result;
}

/** Synthesize project-bound AutomationSites for lanes without an isolated AST site. */
export function fallbackAutomationSites(
  accepted: ProjectEvaluation,
  existing: readonly AutomationSite[],
  handle: (site: { handle: string }) => string,
): AutomationSite[] {
  const projectSite = trySelectProjectSite(accepted);
  if (!projectSite) return [];
  const covered = new Set<string>();
  for (const site of existing) {
    if (site.lanes.length === 1) covered.add(site.lanes[0]!);
  }
  const snapshot = accepted.frame.snapshot;
  const result: AutomationSite[] = [];
  for (const lane of snapshot.automation ?? []) {
    if (covered.has(lane.id) || existing.length + result.length >= DOCUMENT_LIMITS.sites) continue;
    result.push({
      handle: handle({ handle: `${FALLBACK_AUTOMATION_PREFIX}${lane.id}` }),
      fileName: projectSite.fileName,
      expression: projectSite.anchor.expression,
      label: lane.target.parameterId,
      scope: "reference",
      lanes: [lane.id],
      clips: (snapshot.automationClips ?? []).filter((clip) => clip.laneId === lane.id).map((clip) => clip.id),
      source: lane.source,
    });
  }
  return result;
}

export function fallbackHandle(site: SourceSite): { handle: string } {
  return { handle: site.handle };
}
