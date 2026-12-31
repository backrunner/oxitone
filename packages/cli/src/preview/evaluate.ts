/** Runs in a fresh process on every build. Audio generation never occurs here. */
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { projectSnapshotSchema, PREVIEW_MAX_FRAME_BYTES } from "@oxitone/protocol";
import { enableProjectTypeScript } from "../runtime.js";
import {
  extractOxpDeclarativeUis,
  mergeOxpPlugins,
  mergePluginUis,
  resolveManifestOxpPlugins,
} from "../source/plugins/oxp-discovery.js";
import { writeWorkerResult } from "../worker-result.js";

try {
  const entry = resolve(process.argv[2]!);
  const source = resolve(process.argv[3] ?? entry);
  await enableProjectTypeScript();
  const module = await import(pathToFileURL(entry).href);
  const exported = module.default ?? module.createProject ?? module.project;
  const value = await (typeof exported === "function" ? exported() : exported);
  const project = value?.project ?? value;
  if (!project || typeof project.snapshot !== "function")
    throw new Error("Preview entry must export a Project or a factory returning one");
  const snapshot = projectSnapshotSchema.parse(project.snapshot());
  const assetBaseDir = resolve(
    value?.assetBaseDir ?? project.assetBaseDir ?? module.__oxitoneSourceDirectory ?? dirname(source),
  );
  const manifestOxp = await resolveManifestOxpPlugins(assetBaseDir, undefined, snapshot);
  const codeOxp = project.registeredOxpPlugins ?? [];
  const oxpPlugins = mergeOxpPlugins(manifestOxp.oxpPlugins, codeOxp);
  const codeOxpUis = await extractOxpDeclarativeUis(codeOxp);
  const pluginUis = mergePluginUis(project.registeredPluginUis ?? [], [...manifestOxp.pluginUis, ...codeOxpUis]);
  const loadBuiltins = project.loadBuiltins ?? manifestOxp.loadBuiltins;
  const result = JSON.stringify({
    snapshot,
    assetBaseDir,
    plugins: project.registeredPlugins ?? [],
    oxpPlugins,
    vst3Plugins: project.registeredVst3Plugins ?? [],
    allowPlugins: project.pluginPolicy ?? manifestOxp.policy,
    ...(loadBuiltins === undefined ? {} : { loadBuiltins }),
    pluginUis,
  });
  if (Buffer.byteLength(result) > PREVIEW_MAX_FRAME_BYTES) throw new Error("Preview project exceeds 64 MiB");
  writeWorkerResult(result);
} catch (error) {
  console.error(error instanceof Error ? error.stack : String(error));
  process.exitCode = 1;
}
