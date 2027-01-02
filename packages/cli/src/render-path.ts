import { lstat, stat } from "node:fs/promises";
import { basename, dirname, join, parse } from "node:path";
import { ErrorCode, OxitoneError, type AudioExportFormat } from "@oxitone/protocol";
import { isOxi } from "./source/archive/format.js";
import { resolveSourceProject, SOURCE_PROJECT_MANIFEST } from "./source/files/project-config.js";
import { isSourceEntry } from "./source-export.js";

const portable = "oxitone.project.json";

async function exists(path: string): Promise<boolean> {
  try {
    await lstat(path);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
}

/** Only a no-input invocation in a trusted working directory selects its source manifest. */
export async function renderInput(source?: string): Promise<string> {
  if (source !== undefined) {
    if (
      (await stat(source).catch(() => undefined))?.isDirectory() &&
      !(await exists(join(source, portable))) &&
      (await exists(join(source, SOURCE_PROJECT_MANIFEST)))
    ) {
      throw new OxitoneError(
        ErrorCode.InvalidProject,
        "This is a source project. From a trusted folder run oxitone render with no arguments, or name the entry file.",
      );
    }
    return source;
  }
  if (await exists(portable)) return ".";
  if (await exists(SOURCE_PROJECT_MANIFEST)) return (await resolveSourceProject(".")).entry;
  throw new OxitoneError(
    ErrorCode.InvalidProject,
    "No project in this folder. Run oxitone render inside a trusted project or name an entry, .oxi or snapshot.",
  );
}

/** Only select the base name here. Rust publishes the next free take after encoding. */
export async function renderDestination(
  input: string,
  format: AudioExportFormat,
  take: { stems?: boolean; suffix?: string } = {},
): Promise<string> {
  let { dir, name } = parse(input);
  if ((await stat(input)).isDirectory()) {
    dir = input;
    name = "song";
  } else if (basename(input) === portable) {
    dir = dirname(input);
    name = "song";
  } else if (!isOxi(input) && isSourceEntry(input)) {
    dir = (await resolveSourceProject(input)).projectRoot;
  }
  return join(dir, name + (take.stems ? "-stems" : (take.suffix ?? "") + "." + format));
}
