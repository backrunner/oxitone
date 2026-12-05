import { createEngine, dispose, getPluginInfo } from "@oxitone/native";
import { effectPluginIds, engineOptionsSchema, isVisualizerPluginId, visualizerPluginIds } from "@oxitone/protocol";
import { sourceHash } from "../syntax/program.js";
import type { DiscoveredPlugin } from "./plugin-discovery.js";

let builtinCache: DiscoveredPlugin[] | undefined;

export function builtinCatalogPlugins(): DiscoveredPlugin[] {
  if (builtinCache) return structuredClone(builtinCache);
  const engine = createEngine(engineOptionsSchema.parse({}));
  try {
    builtinCache = [
      "oxitone.wavetable",
      "oxitone.additive",
      "oxitone.noise",
      "oxitone.sampler",
      "oxitone.multisampler",
      "oxitone.drumkit",
      "oxitone.slicer",
      ...Object.values(effectPluginIds),
      ...Object.values(visualizerPluginIds),
    ].map((id) => {
      const info = getPluginInfo(engine, id, "1.0.0");
      return {
        reads: [],
        entry: {
          handle: sourceHash(id),
          pluginId: id,
          pluginVersion: "1.0.0",
          displayName: id.slice(8),
          vendor: "Oxitone",
          source: "builtin",
          kind: isVisualizerPluginId(id) ? "visualizer" : info.kind,
          availability: "available",
          validation: "verified",
          parameters: info.parameters,
          usages: [],
        },
      };
    });
    return structuredClone(builtinCache);
  } finally {
    dispose(engine);
  }
}
