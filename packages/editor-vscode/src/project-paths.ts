import { constants } from "node:fs";
import { access, stat } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { resolveSourceProject, type EditorSessionView } from "@oxitone/cli/editor";

const archive = /\.oxi$/i;
type DocumentPaths = Pick<
  NonNullable<EditorSessionView["document"]>,
  "archivePath" | "entry" | "projectRoot" | "files"
>;

export function projectLocation(doc: DocumentPaths): string {
  if (doc.archivePath) return doc.archivePath;
  if (doc.files.some((file) => file.path === join(doc.projectRoot, "oxitone.json"))) return doc.projectRoot;
  return doc.entry ?? doc.projectRoot;
}

export function sourceLabel(doc: DocumentPaths | undefined, path: string): string {
  return doc && within(doc.projectRoot, path) ? relative(doc.projectRoot, path) : path;
}

export function sourceOptions(doc: DocumentPaths, modulesOnly = false) {
  return doc.files
    .filter(({ path }) => !modulesOnly || (path !== doc.entry && isSource(path)))
    .map(({ path }) => ({ label: sourceLabel(doc, path), path }));
}

export function isSource(path: string): boolean {
  return /^.+(?<!\.d)\.(?:ts|mts)$/.test(basename(path));
}

export function projectFile(path: string): boolean {
  return isSource(path) || basename(path) === "oxitone.json" || archive.test(path);
}

export function newProjectPath(path: string, format: "archive" | "folder"): string {
  if (format === "archive") return archive.test(path) ? path : path + ".oxi";
  if (archive.test(path)) throw new Error("Use a name without .oxi for a TypeScript folder.");
  return path;
}

function within(root: string, path: string): boolean {
  const rel = relative(root, path);
  return rel !== ".." && !rel.startsWith(".." + sep) && !isAbsolute(rel);
}

/** A package manager can install dependencies just by running exec. Use an installed CLI directly. */
export async function cliExecutable(configured: string, cwd: string, workspaceRoot?: string): Promise<string> {
  if (configured.trim()) return configured;
  if (workspaceRoot && within(workspaceRoot, cwd)) {
    const root = resolve(workspaceRoot);
    for (let dir = resolve(cwd); ; dir = dirname(dir)) {
      const bin = join(dir, "node_modules/.bin/oxitone");
      try {
        if ((await stat(bin)).isFile()) {
          await access(bin, constants.X_OK);
          return bin;
        }
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      }
      if (dir === root || dir === dirname(dir)) break;
    }
  }
  return "oxitone";
}

/** Starting from an owned helper module opens the song and selects that linked module. */
export async function launchPaths(path: string) {
  const info = await stat(path);
  if (!info.isDirectory() && !(info.isFile() && projectFile(path))) {
    throw new Error("Choose a project folder, oxitone.json, .oxi, .ts or .mts file.");
  }
  if (info.isFile() && archive.test(path)) {
    return { cwd: dirname(path), target: path, linked: undefined, includes: (file: string) => file === path };
  }
  const layout = await resolveSourceProject(path);
  return {
    cwd: layout.projectRoot,
    target: layout.manifestPath ?? layout.entry,
    linked: info.isFile() && isSource(path) ? path : layout.entry,
    includes: (file: string) =>
      file === layout.manifestPath ||
      (layout.sourceRoots.some((root) => within(root, file)) && !layout.exclude.some((item) => within(item, file))),
  };
}

/** A bare name is a sibling. Paths with directories are relative to the project. */
export function modulePath(doc: DocumentPaths, input: string, sibling = doc.entry): string {
  if (!isSource(input)) throw new Error("Use a .ts or .mts source file.");
  return resolve(sibling && basename(input) === input ? dirname(sibling) : doc.projectRoot, input);
}

export function suggestedModule(doc: DocumentPaths): string {
  const names = new Set(doc.files.map((file) => file.path.toLowerCase()));
  const parent = doc.entry ? dirname(doc.entry) : doc.projectRoot;
  for (let index = 1; ; index++) {
    const path = join(parent, "part-" + index + ".ts");
    if (!names.has(path.toLowerCase())) return relative(doc.projectRoot, path);
  }
}
