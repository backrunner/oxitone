import { resolve } from "node:path";
import process from "node:process";
import {
  importProject,
  listImportFormats,
  type ImportArrangementSelector,
  type ImportOutputFormat,
  type ImportPluginMode,
  type ImportProjectOptions,
} from "@oxitone/native";

const help = [
  "Usage:",
  "  oxitone import --list-formats",
  "  oxitone import [flp|auto] <input> -o <output-dir> [--format ts|snapshot|both] [--plugins auto|portable-oxp] [--samples-dir <dir>] [--vst3-dir <dir>] [--arrangement <index|name>] [--keep-empty-mixer] [--no-verify] [--report <path>] [--force]",
].join("\n");

function usage(): never {
  console.error(help);
  process.exit(2);
}

function nextValue(args: readonly string[], index: number, flag: string): string {
  const value = args[index];
  if (!value || value.startsWith("-")) {
    console.error(`Missing value for ${flag}`);
    usage();
  }
  return value;
}

/** Run `oxitone import ...` backed by the native Rust `oxitone-importers` crate. */
export async function runImportCommand(args: readonly string[]): Promise<void> {
  if (args.includes("--help") || args.includes("-h")) return console.log(help);
  if (args.length === 0) {
    usage();
  }
  if (args.length === 1 && args[0] === "--list-formats") {
    console.log(JSON.stringify({ formats: listImportFormats() }, null, 2));
    return;
  }

  const known = new Set(listImportFormats().map((f) => f.formatId.toLowerCase()));
  let pos = 0;
  let format: string | undefined;
  const first = args[pos];
  if (first !== undefined) {
    if (first.toLowerCase() === "auto") {
      pos += 1;
    } else if (known.has(first.toLowerCase())) {
      format = first.toLowerCase();
      pos += 1;
    }
  }

  const inputRaw = args[pos];
  if (!inputRaw || inputRaw.startsWith("-")) usage();
  const inputPath = resolve(inputRaw);
  pos += 1;

  let outputDir: string | undefined;
  let outputFormat: ImportOutputFormat = "ts";
  let pluginMode: ImportPluginMode = "auto";
  const sampleSearchDirs: string[] = [];
  const vst3SearchDirs: string[] = [];
  let arrangement: ImportArrangementSelector | undefined;
  let keepEmptyMixer = false;
  let verify = true;
  let reportPath: string | undefined;
  let force = false;

  while (pos < args.length) {
    const flag = args[pos]!;
    if (flag === "-o" || flag === "--out") {
      outputDir = resolve(nextValue(args, ++pos, flag));
    } else if (flag === "--format") {
      const value = nextValue(args, ++pos, flag).toLowerCase();
      if (value !== "ts" && value !== "snapshot" && value !== "both") usage();
      outputFormat = value;
    } else if (flag === "--plugins") {
      const value = nextValue(args, ++pos, flag).toLowerCase();
      if (value === "auto") pluginMode = "auto";
      else if (value === "portable-oxp" || value === "portableoxp" || value === "oxp") pluginMode = "portableOxp";
      else usage();
    } else if (flag === "--samples-dir") {
      sampleSearchDirs.push(resolve(nextValue(args, ++pos, flag)));
    } else if (flag === "--vst3-dir") {
      vst3SearchDirs.push(resolve(nextValue(args, ++pos, flag)));
    } else if (flag === "--arrangement") {
      const raw = nextValue(args, ++pos, flag);
      const parsed = Number(raw);
      arrangement =
        Number.isInteger(parsed) && parsed >= 0 && String(parsed) === raw ? { index: parsed } : { name: raw };
    } else if (flag === "--keep-empty-mixer") {
      keepEmptyMixer = true;
    } else if (flag === "--no-verify") {
      verify = false;
    } else if (flag === "--verify") {
      verify = true;
    } else if (flag === "--report") {
      reportPath = resolve(nextValue(args, ++pos, flag));
    } else if (flag === "--force") {
      force = true;
    } else {
      usage();
    }
    pos += 1;
  }

  if (!outputDir) usage();
  const options: ImportProjectOptions = {
    inputPath,
    outputDir,
    outputFormat,
    pluginMode,
    sampleSearchDirs,
    vst3SearchDirs,
    keepEmptyMixer,
    verify,
    force,
    ...(format === undefined ? {} : { format }),
    ...(arrangement === undefined ? {} : { arrangement }),
    ...(reportPath === undefined ? {} : { reportPath }),
  };

  const result = importProject(options);
  console.log(JSON.stringify(result, null, 2));
}
