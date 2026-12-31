import { spawn } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { audioInspectionSchema, type AudioInspection, type InspectAudioOptions } from "@oxitone/protocol";
import { bundleProject } from "../bundle.js";
import { enableProjectTypeScript, workerArguments } from "../runtime.js";
import { readEvaluationFailure } from "../source/eval/evaluation-failure.js";
import { resolveManifestOxpPlugins } from "../source/plugins/oxp-discovery.js";
import { readWorkerResult, workerStdio } from "../worker-result.js";

export async function inspectBundle(
  entry: string,
  input: string,
  options: InspectAudioOptions,
): Promise<AudioInspection> {
  await enableProjectTypeScript();
  const module = await import(pathToFileURL(entry).href);
  const exported = module.default ?? module.createProject ?? module.project;
  const value = await (typeof exported === "function" ? exported() : exported);
  const project = value?.project ?? value;
  if (typeof project?.inspectAudio !== "function")
    throw new Error("The inspection entry must export a Project or a factory returning one");
  const assetBaseDir = resolve(
    value?.assetBaseDir ?? project.assetBaseDir ?? module.__oxitoneSourceDirectory ?? dirname(resolve(input)),
  );
  const manifestOxp = await resolveManifestOxpPlugins(assetBaseDir, undefined, project.snapshot?.());
  if (
    manifestOxp.loadBuiltins !== undefined &&
    project.loadBuiltins === undefined &&
    typeof project.withLoadBuiltins === "function"
  ) {
    project.withLoadBuiltins(manifestOxp.loadBuiltins);
  }
  if (manifestOxp.policy && !project.pluginPolicy && typeof project.withPluginPolicy === "function") {
    project.withPluginPolicy(manifestOxp.policy);
  }
  if (typeof project.withOxpRegistration === "function") {
    for (const oxp of manifestOxp.oxpPlugins) {
      project.withOxpRegistration(
        oxp,
        manifestOxp.policy && !project.pluginPolicy ? { allowPlugins: manifestOxp.policy } : undefined,
      );
    }
  }
  return project.inspectAudio({ ...options, assetBaseDir });
}

/** Route project/plugin diagnostics to stderr while reserving the parent's stdout for the JSON document. */
async function inspectQuietly(entry: string, input: string, options: InspectAudioOptions): Promise<AudioInspection> {
  const worker = new URL("./worker.js", import.meta.url);
  const args = workerArguments(worker, entry, JSON.stringify({ input, options }), process.cwd(), [
    dirname(resolve(input)),
    resolve(options.path),
  ]);
  const child = spawn(process.execPath, args, workerStdio("pipe"));
  child.stdout?.pipe(process.stderr, { end: false });
  child.stderr?.pipe(process.stderr, { end: false });
  const chunks: Buffer[] = [];
  readWorkerResult(child, (chunk) => chunks.push(chunk));
  const code = await new Promise<number | null>((accept, reject) => {
    child.once("error", reject);
    child.once("close", accept);
  });
  const result = Buffer.concat(chunks);
  if (code !== 0)
    throw readEvaluationFailure(result) ?? new Error("The inspection process exited before publishing its report");
  return audioInspectionSchema.parse(JSON.parse(result.toString("utf8")));
}

export async function inspectEntry(
  input: string,
  options: InspectAudioOptions,
  json: boolean,
  assetBaseDir?: string,
): Promise<AudioInspection> {
  const directory = await mkdtemp(join(tmpdir(), "oxitone-inspect-"));
  try {
    const entry = join(directory, "project.mjs");
    await bundleProject(input, entry, false, assetBaseDir);
    return await (json ? inspectQuietly(entry, input, options) : inspectBundle(entry, input, options));
  } finally {
    await rm(directory, { force: true, recursive: true });
  }
}
