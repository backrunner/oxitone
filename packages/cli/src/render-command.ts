import { extname } from "node:path";
import { renderInput, renderDestination } from "./render-path.js";
import { trackFileSuffix } from "./render-track.js";
import type { AudioExportFormat, RenderOptions, ResampleQuality, TrackTap } from "@oxitone/protocol";

const FORMATS = new Set(["wav", "flac", "mp3", "ogg", "m4a", "aac"]);
const RESAMPLE_QUALITIES = new Set(["64-sinc", "256-sinc", "512-sinc"]);
const STEMS = new Set(["none", "mixer-channels", "tracks"]);
const TAPS = new Set(["mixer-input", "master"]);

function inferFormatFromOutput(output: string): AudioExportFormat | undefined {
  const ext = extname(output).slice(1).toLowerCase();
  return FORMATS.has(ext) ? (ext as AudioExportFormat) : undefined;
}

function nextArg(argv: string[], index: number, flag: string, usage: () => never): string {
  const value = argv[index + 1];
  if (!value || value.startsWith("-")) {
    console.error(`Missing value for ${flag}`);
    usage();
  }
  return value;
}

function parseNumberArg(raw: string, flag: string, usage: () => never): number {
  const n = Number(raw);
  if (!Number.isFinite(n)) {
    console.error(`Invalid numeric value for ${flag}: ${raw}`);
    usage();
  }
  return n;
}

/** Resolve defaults only after parsing flags so --format and --stems can shape the target. */
export async function parseRenderArgs(argv: string[], usage: () => never) {
  const rest = argv.slice(1);
  const source = rest[0]?.startsWith("-") ? undefined : rest.shift();
  const output = rest[0]?.startsWith("-") ? undefined : rest.shift();
  if (source === "" || output === "") usage();
  const options: RenderOptions = { path: output ?? "" };
  const inferred = output && inferFormatFromOutput(output);
  if (inferred) options.format = inferred;
  let track: string | undefined;
  let tap: TrackTap | undefined;

  for (let i = 0; i < rest.length; i++) {
    const flag = rest[i]!;
    if (flag === "--format") {
      const value = nextArg(rest, i++, flag, usage).toLowerCase();
      if (!FORMATS.has(value)) usage();
      options.format = value as AudioExportFormat;
    } else if (flag === "--sample-rate") {
      options.sampleRate = parseNumberArg(nextArg(rest, i++, flag, usage), flag, usage);
    } else if (flag === "--bit-depth") {
      const raw = nextArg(rest, i++, flag, usage);
      options.bitDepth = raw === "float32" ? "float32" : (parseNumberArg(raw, flag, usage) as 16 | 24);
    } else if (flag === "--dither") {
      const raw = nextArg(rest, i++, flag, usage);
      if (raw !== "tpdf" && raw !== "none") usage();
      options.dither = raw;
    } else if (flag === "--bitrate-kbps") {
      options.bitrateKbps = parseNumberArg(nextArg(rest, i++, flag, usage), flag, usage);
    } else if (flag === "--quality") {
      options.quality = parseNumberArg(nextArg(rest, i++, flag, usage), flag, usage);
    } else if (flag === "--compression-level") {
      options.compressionLevel = parseNumberArg(nextArg(rest, i++, flag, usage), flag, usage);
    } else if (flag === "--resample-quality") {
      const raw = nextArg(rest, i++, flag, usage);
      if (!RESAMPLE_QUALITIES.has(raw)) usage();
      options.resampleQuality = raw as ResampleQuality;
    } else if (flag === "--stems") {
      const raw = nextArg(rest, i++, flag, usage);
      if (!STEMS.has(raw)) usage();
      options.stems = raw as "none" | "mixer-channels" | "tracks";
    } else if (flag === "--track") {
      track = nextArg(rest, i++, flag, usage);
    } else if (flag === "--tap") {
      const raw = nextArg(rest, i++, flag, usage);
      if (!TAPS.has(raw)) usage();
      tap = raw as TrackTap;
    } else if (flag === "--tail-seconds") {
      options.tailSeconds = parseNumberArg(nextArg(rest, i++, flag, usage), flag, usage);
    } else if (flag === "--metronome") {
      options.includeMetronome = true;
    } else {
      console.error(`Unknown render option ${JSON.stringify(flag)}`);
      usage();
    }
  }
  const stems = options.stems !== undefined && options.stems !== "none";
  if (track !== undefined && stems) {
    console.error("--track writes one file and cannot be combined with --stems");
    usage();
  }
  if (tap !== undefined && track === undefined) {
    console.error("--tap needs --track");
    usage();
  }
  // A name is resolved to its ID once the project is loaded.
  if (track !== undefined) options.track = { id: track, ...(tap && { tap }) };
  if (output && !stems && extname(output) && !inferred && !/\.oxi$/i.test(output)) {
    console.error("Choose a supported audio extension for " + JSON.stringify(output));
    usage();
  }
  const input = await renderInput(source);
  if (!output) {
    options.path = await renderDestination(input, options.format ?? "wav", {
      stems,
      ...(track !== undefined && { suffix: trackFileSuffix(track) }),
    });
    options.ifExists = "number";
  }
  return { input, options };
}
