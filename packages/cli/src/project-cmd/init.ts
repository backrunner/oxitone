import { defaults, starterFiles, type Starter } from "./starter.js";
import { lstat, mkdir, mkdtemp, open, readdir, realpath, rm, rmdir, unlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { generatedPath, insideOrEqual } from "../source/files/source-tree.js";
import { isOxi } from "../source/archive/format.js";
import { packProject } from "../source/archive/pack.js";

function invalidLocation(root: string) {
  return new OxitoneError(
    ErrorCode.InvalidProject,
    `Choose a project folder outside generated and dependency directories. No files changed in ${root}`,
  );
}

/** Early feedback for the wizard. The writer rechecks and creates every file exclusively. */
export async function checkDestination(root: string): Promise<void> {
  if (/\p{Cc}/u.test(root)) {
    throw new OxitoneError(ErrorCode.InvalidProject, "Use a project name without control characters.");
  }
  const archive = isOxi(root);
  if (archive && !basename(root).slice(0, -4).trim())
    throw new OxitoneError(ErrorCode.InvalidProject, "Give the .oxi file a name.");
  if (!archive && generatedPath(resolve(root))) throw invalidLocation(root);
  const info = await lstat(root).catch((error: NodeJS.ErrnoException) => {
    if (error.code === "ENOENT") return;
    throw error;
  });
  if (!info) return;
  if (archive) throw new OxitoneError(ErrorCode.InvalidProject, `Destination already exists: ${root}`);
  if (
    !info.isDirectory() ||
    (await readdir(root, { withFileTypes: true })).some(
      (item) => item.name !== ".git" && !(item.name === ".DS_Store" && item.isFile()),
    )
  )
    throw new OxitoneError(ErrorCode.InvalidProject, `Choose a new or empty directory. No files changed in ${root}`);
}

async function createStarter(root: string, title: string, starter: Starter): Promise<void> {
  const created = await mkdir(root, { recursive: true });
  const src = join(root, "src");
  let createdSource = false;
  const written: string[] = [];
  try {
    await checkDestination(root);
    if (generatedPath(await realpath(root))) throw invalidLocation(root);
    const files = await starterFiles(root, title, starter);
    await mkdir(src);
    createdSource = true;
    for (const [relative, text] of Object.entries(files)) {
      const path = join(root, relative);
      const handle = await open(path, "wx");
      written.push(path);
      try {
        await handle.writeFile(text);
      } finally {
        await handle.close();
      }
    }
  } catch (error) {
    for (const path of written) await unlink(path).catch(() => {});
    if (createdSource) await rmdir(src).catch(() => {});
    if (created) {
      // Recursive mkdir returns the first directory it created. Remove only empty directories.
      const first = resolve(created);
      for (let dir = resolve(root); insideOrEqual(first, dir); dir = dirname(dir)) {
        try {
          await rmdir(dir);
        } catch {
          break;
        }
        if (dir === first) break;
      }
    }
    throw error;
  }
}

async function createPackedStarter(path: string, title: string, starter: Starter): Promise<void> {
  const directory = await mkdtemp(join(tmpdir(), "oxitone-new-"));
  try {
    await createStarter(directory, title, starter);
    await packProject(directory, path);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

export async function createProject(root: string, starter = defaults): Promise<void> {
  const title =
    basename(resolve(root))
      .replace(/\.oxi$/i, "")
      .trim() || "Untitled";
  try {
    await checkDestination(root);
    if (isOxi(root)) await createPackedStarter(root, title, starter);
    else await createStarter(root, title, starter);
  } catch (error) {
    if (OxitoneError.isOxitoneError(error)) throw error;
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `Cannot create project at ${root}: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
}

export async function runInit(args: readonly string[]): Promise<void> {
  const help =
    "Usage: oxitone init [directory|song.oxi]\nCreate a TypeScript song in a new .oxi file or empty directory (default .).\nNo packages are downloaded. Try oxitone init my-song";
  if (args.length === 1 && (args[0] === "-h" || args[0] === "--help")) {
    console.log(help);
    return;
  }
  const directory = args[0] ?? ".";
  if (args.length > 1 || directory.startsWith("-") || !directory.trim()) {
    console.error(help);
    process.exitCode = 2;
    return;
  }
  const root = resolve(directory);
  await createProject(root);
  const { printCreated } = await import("./created.js");
  printCreated(root, defaults, false);
}
