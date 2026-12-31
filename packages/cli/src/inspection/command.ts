import { createReadStream } from "node:fs";
import { join } from "node:path";
import { pipeline } from "node:stream/promises";
import { parseArgs } from "node:util";
import { createEngine, dispose, inspectAudio, registerOxp } from "@oxitone/native";
import {
  engineOptionsSchema,
  inspectAudioOptionsSchema,
  type AudioTap,
  type InspectAudioOptions,
} from "@oxitone/protocol";
import { inspectEntry } from "./entry.js";
import { loadInput } from "../input.js";
import { resolveSourceProject, tryResolveSourceManifest } from "../source/files/project-config.js";
import { resolveManifestOxpPlugins } from "../source/plugins/oxp-discovery.js";
import { isOxi } from "../source/archive/format.js";
import { withSourceDirectory } from "../source/archive/session.js";

const help = `oxitone inspect <entry.ts|song.oxi|project.mjs|snapshot.json|project-directory> <output-directory>
  --bars 25..33 | --frames 100..1200    Start inclusive, end exclusive
  --tap master | instrument:CHANNEL[:PORT] | clip:CLIP | postInserts:CHANNEL |
        postFader:CHANNEL | bus:BUS | masterSend:BUS    Repeat to observe several positions
  --tracks TRACK,TRACK      Audition the selected performance clips through the full graph
  --without TRACK,TRACK     Compare Master with these performance clips disabled
  --bypass INSTANCE         Compare Master with this insert bypassed
  --probe CHANNEL [--note 60@0.88]    Use scheduled pitches or repeat --note
  --audio                   Include float32 stereo WAVs
  --json                    Write the standalone analysis.json to stdout
  --tail SECONDS            Extend the observation along the project timeline`;

function tap(value: string): AudioTap {
  const [stage, id, port, ...rest] = value.split(":");
  if (rest.length || (port !== undefined && stage !== "instrument")) throw new Error(`Invalid tap ${value}`);
  if (stage === "master" && id === undefined) return { stage };
  if (id) {
    if (stage === "instrument" && (port === undefined || /^\d+$/.test(port)))
      return { stage, channelId: id, port: Number(port ?? 0) };
    if (stage === "clip") return { stage, clipId: id };
    if (stage === "postFader" || stage === "postInserts") return { stage, channelId: id };
    if (stage === "bus" || stage === "masterSend") return { stage, busId: id };
  }
  throw new Error(`Invalid tap ${value}`);
}

export function parseInspectionArgs(args: string[]) {
  const { values, positionals } = parseArgs({
    args,
    allowPositionals: true,
    options: {
      bars: { type: "string" },
      frames: { type: "string" },
      tap: { type: "string", multiple: true },
      tracks: { type: "string" },
      without: { type: "string" },
      bypass: { type: "string" },
      probe: { type: "string" },
      note: { type: "string", multiple: true },
      audio: { type: "boolean" },
      json: { type: "boolean", default: false },
      tail: { type: "string" },
    },
  });
  if (positionals.length !== 2) throw new Error(help);
  const [input, path] = positionals as [string, string];
  const options: InspectAudioOptions = { path };
  const range = values.bars ?? values.frames;
  if (range !== undefined) {
    const parts = /^(\d+)\.\.(\d+)$/.exec(range);
    if (!parts || (values.bars !== undefined && values.frames !== undefined))
      throw new Error("Choose one half-open bar or frame range");
    const [a, b] = [parts[1]!, parts[2]!];
    options.start = values.bars !== undefined ? { bar: Number(a) } : { frames: a };
    options.end = values.bars !== undefined ? { bar: Number(b) } : { frames: b };
  }
  if ([values.tracks, values.without, values.bypass, values.probe].filter((v) => v !== undefined).length > 1)
    throw new Error("Choose one audition, comparison or probe");
  if (values.note && values.probe === undefined) throw new Error("--note requires --probe");
  if (values.probe !== undefined) {
    const notes = values.note?.map((v) => {
      const match = /^(\d+)@(\d*\.?\d+)$/.exec(v);
      if (!match) throw new Error("Use --note MIDI_PITCH@VELOCITY");
      return { pitch: Number(match[1]), velocity: Number(match[2]) };
    });
    options.selection = { kind: "probe", channelId: values.probe, notes };
  }
  if (values.tracks !== undefined) options.selection = { kind: "audition", trackIds: values.tracks.split(",") };
  if (values.without !== undefined) options.selection = { kind: "compareWithout", trackIds: values.without.split(",") };
  if (values.bypass !== undefined) options.selection = { kind: "compareBypass", instanceId: values.bypass };
  if (values.tap) options.taps = values.tap.map(tap);
  if (values.tail !== undefined) options.tailSeconds = Number(values.tail);
  if (values.audio) options.includeAudio = true;
  return { input, options: inspectAudioOptionsSchema.parse(options), json: values.json };
}

async function inspectSnapshot(input: string, options: InspectAudioOptions) {
  const project = await loadInput(input);
  const manifestOxp = await resolveManifestOxpPlugins(project.assetBaseDir, undefined, project.snapshot);
  const engine = createEngine(
    engineOptionsSchema.parse({
      ...(manifestOxp.policy ? { allowPlugins: manifestOxp.policy } : {}),
      ...(manifestOxp.loadBuiltins !== undefined ? { loadBuiltins: manifestOxp.loadBuiltins } : {}),
    }),
  );
  try {
    for (const oxp of manifestOxp.oxpPlugins) registerOxp(engine, oxp);
    return inspectAudio(engine, project.snapshot, { ...options, assetBaseDir: project.assetBaseDir });
  } finally {
    dispose(engine);
  }
}

export async function runInspection(args: string[]): Promise<void> {
  if (args.length === 1 && ["--help", "-h"].includes(args[0]!)) {
    console.log(help);
    return;
  }
  const { input, options, json } = parseInspectionArgs(args);
  const manifest = await tryResolveSourceManifest(input);
  let report;
  if (isOxi(input)) {
    report = await withSourceDirectory(input, async (root) => {
      const resolved = await resolveSourceProject(root);
      return inspectEntry(resolved.entry, options, json, root);
    });
  } else if (manifest) {
    report = await inspectEntry(manifest.entry, options, json, manifest.projectRoot);
  } else if (/\.(?:[cm]?[jt]s|tsx)$/i.test(input)) {
    const resolved = await resolveSourceProject(input);
    report = await inspectEntry(resolved.entry, options, json, resolved.projectRoot);
  } else {
    report = await inspectSnapshot(input, options);
  }
  if (json) {
    if (!report.analysis)
      throw new Error("The project SDK did not publish analysis.json. Rebuild the entry with the current SDK.");
    await pipeline(createReadStream(join(report.directory, report.analysis)), process.stdout, { end: false });
  } else {
    console.log(JSON.stringify(report, null, 2));
  }
}
