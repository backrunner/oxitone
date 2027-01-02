import { spawn } from "node:child_process";
import { lstat, mkdir, realpath, writeFile } from "node:fs/promises";
import { isAbsolute, join, relative, resolve } from "node:path";
import { executeMcpAction, type GeneratorRunInput, type GeneratorRunOutput, type MusicalContext } from "@oxitone/mcp";
import { createEngine, dispose, registerOxp, registerPlugin, registerVst3, renderWav } from "@oxitone/native";
import {
  beatToWire,
  engineOptionsSchema,
  ErrorCode,
  OxitoneError,
  type GeneratorAction,
  type GeneratorClipRef,
  type GeneratorFieldValue,
  type OxitoneErrorCode,
} from "@oxitone/protocol";
import { workerArguments } from "../../runtime.js";
import { readWorkerResult, workerStdio } from "../../worker-result.js";
import { restoreProject } from "../editing/project-edit-writer.js";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import type { DiscoveredGenerator } from "./generator-discovery.js";

export function buildMusicalContext(
  before: ProjectEvaluation,
  startBeat: number,
  durationBeats: number,
): MusicalContext {
  const project = restoreProject(before);
  // One tempo has to describe the whole section, so a changing one is averaged over its real
  // length: material made at this BPM then fills the section exactly.
  const span = project.tempoSpan(startBeat, startBeat + durationBeats);
  const elapsed = span.endSeconds - span.startSeconds;
  const bpm = span.minBpm === span.maxBpm || elapsed <= 0 ? span.startBpm : (durationBeats * 60) / elapsed;
  const { bar } = project.beatsToBarBeat(startBeat);
  const beatsPerBar = project.beatsPerBarAt(bar);
  const activeSig = [...project.timeSignatureMap].filter((seg) => seg.startBar <= bar).at(-1) ?? {
    numerator: 4,
    denominator: 4,
  };
  return {
    bpm,
    timeSignature: [activeSig.numerator, activeSig.denominator],
    startBeat,
    durationBeats,
    bars: durationBeats / Math.max(beatsPerBar, 0.25),
    durationSeconds: (durationBeats * 60) / bpm,
  };
}

export async function resolveSourceClipAudio(
  before: ProjectEvaluation,
  root: string,
  ref: GeneratorClipRef,
): Promise<string> {
  const project = restoreProject(before);
  const sample = project.samples[ref.sample];
  const clip = project.sampleClips[ref.clip];
  if (!sample || !clip || clip.toSpec().sampleId !== sample.id) {
    throw new OxitoneError(ErrorCode.EditTargetMissing, "Source audio clip no longer exists");
  }
  const realBase = await realpath(resolve(before.frame.assetBaseDir ?? root));
  const resolved = resolve(realBase, sample.assetUri);
  const info = await lstat(resolved);
  if (!info.isFile() || info.size > 256 * 1024 * 1024) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Source sample file is unavailable");
  }
  const realResolved = await realpath(resolved);
  const rel = relative(realBase, realResolved);
  if (isAbsolute(rel) || rel === ".." || rel.startsWith("../")) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Source sample escapes assetBaseDir");
  }
  return realResolved;
}

/** Pure offline bounce via native engine; never opens a system audio device. */
export async function renderReferenceAudio(
  before: ProjectEvaluation,
  root: string,
  startBeat: number,
  durationBeats: number,
  stagingDir: string,
): Promise<string> {
  await mkdir(stagingDir, { recursive: true });
  const outputPath = join(stagingDir, "reference.wav");
  const engine = createEngine(
    engineOptionsSchema.parse({
      sampleRate: before.frame.snapshot.sampleRate,
      blockSize: before.frame.snapshot.blockSize,
      allowPlugins: before.frame.allowPlugins,
      ...(before.frame.loadBuiltins === undefined ? {} : { loadBuiltins: before.frame.loadBuiltins }),
      audioBackend: "simulated",
    }),
  );
  try {
    for (const plugin of before.frame.plugins) registerPlugin(engine, plugin);
    for (const oxp of before.frame.oxpPlugins ?? []) registerOxp(engine, oxp);
    for (const plugin of before.frame.vst3Plugins) registerVst3(engine, plugin);
    renderWav(engine, before.frame.snapshot, {
      path: outputPath,
      assetBaseDir: resolve(before.frame.assetBaseDir ?? root),
      start: { beat: beatToWire(startBeat) },
      end: { beat: beatToWire(startBeat + durationBeats) },
      tailSeconds: 0,
      respectSolo: true,
    });
    return outputPath;
  } finally {
    dispose(engine);
  }
}

async function runModuleWorker(
  entryPath: string,
  cwd: string,
  input: GeneratorRunInput,
  stagingDir: string,
  signal: AbortSignal,
): Promise<GeneratorRunOutput> {
  const requestPath = join(stagingDir, "module-request.json");
  await writeFile(requestPath, JSON.stringify({ entryPath, input, stagingDir }), "utf8");
  const worker = new URL("./generator-module-worker.js", import.meta.url);
  return new Promise((resolveRun, rejectRun) => {
    const child = spawn(process.execPath, workerArguments(worker, requestPath, "", cwd), {
      cwd,
      ...workerStdio("ignore"),
      windowsHide: true,
    });
    const chunks: Buffer[] = [];
    let bytes = 0;
    let stderr = "";
    let failure: Error | undefined;
    const stop = (error: Error) => {
      failure ??= error;
      child.kill("SIGKILL");
    };
    const abort = () => stop(new OxitoneError(ErrorCode.PluginHostTimeout, "Generator task cancelled"));
    signal.addEventListener("abort", abort, { once: true });
    if (signal.aborted) abort();
    const timer = setTimeout(
      () => stop(new OxitoneError(ErrorCode.PluginHostTimeout, "Generator module timed out")),
      120_000,
    );
    child.stderr?.on("data", (chunk: Buffer) => {
      stderr = (stderr + chunk.toString()).slice(-8192);
    });
    readWorkerResult(child, (chunk) => {
      bytes += chunk.length;
      if (bytes > 64 * 1024 * 1024) stop(new OxitoneError(ErrorCode.BudgetExceeded, "Generator output exceeds 64 MiB"));
      else chunks.push(chunk);
    });
    child.on("error", (error) => {
      failure ??= new OxitoneError(ErrorCode.PluginHostUnavailable, error.message);
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      signal.removeEventListener("abort", abort);
      if (failure) {
        rejectRun(failure);
        return;
      }
      try {
        const parsed = JSON.parse(Buffer.concat(chunks).toString("utf8")) as {
          ok?: boolean;
          output?: GeneratorRunOutput;
          error?: { code: OxitoneErrorCode; message: string };
        };
        if (parsed.ok && parsed.output) {
          resolveRun(parsed.output);
          return;
        }
        rejectRun(
          new OxitoneError(
            parsed.error?.code ?? ErrorCode.PluginHostCrashed,
            parsed.error?.message || stderr || `Generator module exited (${code ?? "signal"})`,
          ),
        );
      } catch {
        rejectRun(
          new OxitoneError(ErrorCode.PluginHostCrashed, stderr || `Generator module exited (${code ?? "signal"})`),
        );
      }
    });
  });
}

export async function runGeneratorPlugin(
  generator: DiscoveredGenerator,
  action: GeneratorAction,
  values: Record<string, GeneratorFieldValue>,
  musicalContext: MusicalContext,
  options: {
    stagingDir: string;
    signal: AbortSignal;
    referenceAudioPath?: string;
    sourceAudioPath?: string;
    reportProgress: (progress: string) => void;
  },
): Promise<GeneratorRunOutput> {
  await mkdir(options.stagingDir, { recursive: true });
  const input: GeneratorRunInput = {
    actionId: action.id,
    actionKind: action.kind,
    values,
    musicalContext,
    ...(options.referenceAudioPath === undefined ? {} : { referenceAudioPath: options.referenceAudioPath }),
    ...(options.sourceAudioPath === undefined ? {} : { sourceAudioPath: options.sourceAudioPath }),
  };
  if (!generator.manifest) {
    throw new OxitoneError(ErrorCode.EditTargetMissing, "Generator manifest is invalid");
  }
  if (generator.manifest.kind === "mcp") {
    return executeMcpAction(
      {
        transport: generator.manifest.transport,
        ...(generator.manifest.polling ? { polling: generator.manifest.polling } : {}),
      },
      input,
      {
        signal: options.signal,
        stagingDir: options.stagingDir,
        reportProgress: options.reportProgress,
      },
    );
  }
  if (!generator.entryPath) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Generator module entry is missing");
  }
  const output = await runModuleWorker(generator.entryPath, generator.cwd, input, options.stagingDir, options.signal);
  await validateModuleAudioFiles(output);
  return output;
}

async function validateRegularAudioFile(filePath: unknown): Promise<void> {
  if (typeof filePath !== "string" || !filePath) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Generator output audio path is missing");
  }
  const info = await lstat(filePath);
  if (!info.isFile() || info.size <= 0 || info.size > 256 * 1024 * 1024) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Generated audio file is unavailable or exceeds 256 MiB");
  }
}

async function validateModuleAudioFiles(output: GeneratorRunOutput): Promise<void> {
  if (!output || typeof output !== "object" || !("kind" in output)) return;
  if (output.kind === "audioTakes" && Array.isArray(output.takes)) {
    for (const take of output.takes) await validateRegularAudioFile(take?.path);
  } else if (output.kind === "audioStems" && Array.isArray(output.stems)) {
    for (const stem of output.stems) await validateRegularAudioFile(stem?.path);
  }
}
