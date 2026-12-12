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
    const placements = tracks
      .flatMap((track) => track.clips)
      .flatMap((clip) =>
        [...captures]
          .filter(([, capture]) => capture.count === 1 && capture.values.has(clip))
          .map(([handle]) => ({ handle, clipId: clip.id })),
      );
    const sites = [];
    const lanes: AutomationLane[] = project.automationLanes;
    const automationSites = [...captures]
      .filter(([, capture]) => capture.count === 1)
      .flatMap(([handle, capture]) => {
        const matching = lanes.filter((lane) => capture.values.has(lane.source));
        return matching.length
          ? [{ handle, lanes: matching.map((lane) => lane.id), source: matching[0]!.source.toSpec() }]
          : [];
      });
    const laneCaptures = lanes.flatMap((lane) =>
      [...captures]
        .filter(([, capture]) => capture.count === 1 && capture.values.has(lane))
        .map(([handle]) => ({ handle, laneId: lane.id })),
    );
    for (const pattern of patterns)
      for (const [handle, capture] of captures) {
        // Identity comparison does not invoke any getters on arbitrary captured user values.
        if (pattern.parts.length === 0 && capture.values.has(pattern))
          sites.push({ handle, patternId: pattern.id, invocations: capture.count, source: pattern.toSource() });
      }
    const arrangementOrder = {
      patterns: patterns.map((p) => p.id),
      tracks: tracks.map((t) => t.id),
      channels: project.channels.map((c: { id: string }) => c.id),
      mixerChannels: project.mixerChannels.map((b: { id: string }) => b.id),
      samples: project.samples.map((s: { id: string }) => s.id),
      automation: lanes.map((l) => l.id),
      patternClips: tracks.flatMap((t) => t.clips).map((c) => c.id),
      sampleClips: project.sampleClips.map((c: { id: string }) => c.id),
      automationClips: project.automationClips.map((c: { id: string }) => c.id),
    };
    const projectCaptures = [...captures]
      .filter(([, c]) => c.count === 1 && c.values.has(project))
      .map(([handle]) => handle);
    const resultCaptures =
      value === project
        ? []
        : [...captures].filter(([, c]) => c.count === 1 && c.values.has(value)).map(([handle]) => handle);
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
