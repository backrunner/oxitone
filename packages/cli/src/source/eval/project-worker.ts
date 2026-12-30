import { realpathSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { projectSnapshotSchema } from "@oxitone/protocol";
import type { Pattern, Track, AutomationLane } from "@oxitone/core";
import { trackModuleReads } from "./module-read-hooks.js";
import { configurationCaptures } from "../plugins/configuration-captures.js";
import { writeEvaluationFailure } from "./evaluation-failure.js";
import { enableProjectTypeScript } from "../../runtime.js";
import { writeWorkerResult } from "../../worker-result.js";

try {
  const bundle = realpathSync(resolve(process.argv[2]!)),
    key = process.argv[3]!;
  const captures = new Map<string, { count: number; values: Set<unknown> }>();
  let count = 0;
  Object.defineProperty(globalThis, key, {
    configurable: true,
    value(handle: string, value: unknown) {
      if (++count > 800_000) throw new Error("project execution exceeds source capture budget");
      const capture = captures.get(handle) ?? { count: 0, values: new Set() };
      capture.count++;
      capture.values.add(value);
      captures.set(handle, capture);
      return value;
    },
  });
  await enableProjectTypeScript();
  const tracking = trackModuleReads(bundle);
  try {
    const loaded = await import(pathToFileURL(bundle).href);
    const exportName = loaded.default != null ? "default" : loaded.createProject != null ? "createProject" : "project";
    const exported = loaded[exportName];
    const value = await (typeof exported === "function" ? exported() : exported);
    const project = value?.project ?? value;
    if (!project || typeof project.snapshot !== "function")
      throw new Error("DAW entry must export a Project or a factory returning one");
    const snapshot = projectSnapshotSchema.parse(project.snapshot());
    const patterns: Pattern[] = project.patterns;
    const tracks: Track[] = project.tracks;
    // Index identities without reading properties of arbitrary captured values.
    // A repeated call can describe a Pattern but never one particular placement.
    const single = new Map<unknown, string[]>();
    const sources = new Map<unknown, { handle: string; invocations: number }[]>();
    for (const pattern of patterns) if (!pattern.parts.length) sources.set(pattern, []);
    for (const [handle, capture] of captures) {
      for (const value of capture.values) {
        sources.get(value)?.push({ handle, invocations: capture.count });
        if (capture.count === 1) {
          const handles = single.get(value);
          if (handles) handles.push(handle);
          else single.set(value, [handle]);
        }
      }
    }
    const clips = tracks.flatMap((track) => track.clips);
    const placements = clips.flatMap((clip) => (single.get(clip) ?? []).map((handle) => ({ handle, clipId: clip.id })));
    const sites = patterns.flatMap((pattern) =>
      (sources.get(pattern) ?? []).map((site) => ({ ...site, patternId: pattern.id, source: pattern.toSource() })),
    );
    const lanes: AutomationLane[] = project.automationLanes;
    const laneSources = new Map<string, AutomationLane[]>();
    for (const lane of lanes) {
      for (const handle of single.get(lane.source) ?? []) {
        const group = laneSources.get(handle);
        if (group) group.push(lane);
        else laneSources.set(handle, [lane]);
      }
    }
    // Keep source order for shared sources and lane order within each boundary.
    const automationSites = [...captures.keys()].flatMap((handle) => {
      const matching = laneSources.get(handle);
      return matching ? [{ handle, lanes: matching.map((lane) => lane.id), source: matching[0]!.source.toSpec() }] : [];
    });
    const laneCaptures = lanes.flatMap((lane) =>
      (single.get(lane) ?? []).map((handle) => ({ handle, laneId: lane.id })),
    );
    const arrangementOrder = {
      patterns: patterns.map((p) => p.id),
      tracks: tracks.map((t) => t.id),
      channels: project.channels.map((c: { id: string }) => c.id),
      mixerChannels: project.mixerChannels.map((b: { id: string }) => b.id),
      samples: project.samples.map((s: { id: string }) => s.id),
      automation: lanes.map((l) => l.id),
      patternClips: clips.map((c) => c.id),
      sampleClips: project.sampleClips.map((c: { id: string }) => c.id),
      automationClips: project.automationClips.map((c: { id: string }) => c.id),
    };
    const projectCaptures = single.get(project) ?? [];
    const resultCaptures = value === project ? [] : (single.get(value) ?? []);
    const patternSources = Object.fromEntries(
      patterns.filter((pattern) => pattern.parts.length === 0).map((pattern) => [pattern.id, pattern.toSource()]),
    );
    const result = JSON.stringify({
      snapshot,
      sites,
      patternSources,
      placements,
      automationSites,
      laneCaptures,
      arrangementOrder,
      projectCaptures,
      resultCaptures,
      projectExport: exported === project ? exportName : undefined,
      ...configurationCaptures(project, captures),
      reads: tracking.snapshot(),
      assetBaseDir: resolve(
        value?.assetBaseDir ?? project.assetBaseDir ?? loaded.__oxitoneSourceDirectory ?? dirname(bundle),
      ),
      plugins: project.registeredPlugins ?? [],
      oxpPlugins: project.registeredOxpPlugins ?? [],
      vst3Plugins: project.registeredVst3Plugins ?? [],
      allowPlugins: project.pluginPolicy,
      loadBuiltins: project.loadBuiltins,
      pluginUis: project.registeredPluginUis ?? [],
    });
    if (Buffer.byteLength(result) > 64 * 1024 * 1024) throw new Error("project evaluation exceeds 64 MiB");
    writeWorkerResult(result);
  } finally {
    tracking.close?.();
    delete (globalThis as Record<string, unknown>)[key];
  }
} catch (error) {
  writeEvaluationFailure(error);
  console.error(error instanceof Error ? error.stack : error);
  process.exitCode = 1;
}
