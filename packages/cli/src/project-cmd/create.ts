import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { usageFor } from "../help.js";
import { isOxi } from "../source/archive/format.js";
import { printCreated } from "./created.js";
import { checkDestination, createProject } from "./init.js";
import { defaults, type Starter } from "./starter.js";
import { Cancelled, choose, field, intro } from "./setup-prompt.js";

interface Options extends Partial<Starter> {
  path?: string;
  yes: boolean;
  json: boolean;
}

const defaultPath = "my-song";
const tempoHint = "Choose a tempo between 20 and 999 BPM.";
const archiveHint = "Remove the trailing slash for a single .oxi file, or choose a folder name without .oxi.";

function tempo(value: string | undefined): number | undefined {
  if (!value || !/^\d+(\.\d+)?$/.test(value)) return;
  const bpm = Number(value);
  return bpm >= 20 && bpm <= 999 ? bpm : undefined;
}

function parse(args: readonly string[]): Options {
  const options: Options = { yes: false, json: false };
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!;
    if (arg === "--yes" || arg === "-y") options.yes = true;
    else if (arg === "--json") options.json = true;
    else if (arg === "--template") {
      const name = args[++i];
      if (name !== "empty" && name !== "starter") throw new Error("Choose --template starter or --template empty.");
      options.template = name;
    } else if (arg === "--bpm") {
      const bpm = tempo(args[++i]);
      if (!bpm) throw new Error(tempoHint);
      options.bpm = bpm;
    } else if (arg.startsWith("-") || !arg.trim() || options.path !== undefined) {
      throw new Error("Unexpected argument " + JSON.stringify(arg));
    } else if (arg.endsWith("/") && isOxi(resolve(arg))) throw new Error(archiveHint);
    else options.path = arg;
  }
  if (!options.path && !options.yes && (options.json || !process.stdin.isTTY || !process.stderr.isTTY)) {
    throw new Error("Supply a project path or use --yes for defaults. Try oxitone create my-song");
  }
  return options;
}

async function choosePath(): Promise<string> {
  for (;;) {
    const name = await field("Project path", defaultPath);
    const path = name === "~" ? homedir() : name.startsWith("~/") ? join(homedir(), name.slice(2)) : resolve(name);
    if (name.endsWith("/") && isOxi(path)) {
      console.error(archiveHint);
      continue;
    }
    const archive =
      !isOxi(path) &&
      ![".", "..", "~"].includes(name) &&
      !name.endsWith("/") &&
      (await choose(
        "Storage",
        ["Folder", "Edit TypeScript and assets", "Source files"],
        ["Single .oxi", "Keep everything together", "All in one"],
      )) === 1;
    const root = archive ? path + ".oxi" : path;
    try {
      await checkDestination(root);
      return root;
    } catch (error) {
      console.error(error instanceof Error ? error.message : String(error));
    }
  }
}

async function guided(options: Options) {
  intro();
  const root = await choosePath();
  const template =
    options.template ??
    ((await choose(
      "Start with",
      ["Keys", "Four editable notes", "4 notes"],
      ["Empty", "Start without tracks", "0 tracks"],
    )) === 0
      ? "starter"
      : "empty");
  let bpm = options.bpm;
  while (bpm === undefined) {
    bpm = tempo(await field("Tempo in BPM", String(defaults.bpm)));
    if (!bpm) console.error(tempoHint);
  }
  return { root, starter: { template, bpm } satisfies Starter };
}

export async function runCreate(args: readonly string[]): Promise<void> {
  let options: Options;
  try {
    options = parse(args);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(args.includes("--json") ? JSON.stringify({ message }) : message + "\n\n" + usageFor("create"));
    process.exitCode = 2;
    return;
  }
  try {
    const { root, starter } =
      options.path || options.yes
        ? {
            root: resolve(options.path ?? defaultPath),
            starter: { template: options.template ?? defaults.template, bpm: options.bpm ?? defaults.bpm },
          }
        : await guided(options);
    await createProject(root, starter);
    printCreated(root, starter, options.json);
  } catch (error) {
    if (error instanceof Cancelled) {
      console.error("\nCancelled. No project created.");
      process.exitCode = 130;
    } else if (options.json) throw error;
    else {
      console.error(error instanceof Error ? error.message : String(error));
      process.exitCode = 1;
    }
  }
}
