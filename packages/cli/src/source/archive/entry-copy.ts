import { constants } from "node:fs";
import { copyFile, lstat, mkdir, mkdtemp, realpath, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { SOURCE_PROJECT_FORMAT_VERSION } from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { SOURCE_PROJECT_MANIFEST } from "../files/project-config.js";
import { checkPath, checkCount, invalid, omitName } from "./format.js";
import { changed, identity } from "./io.js";
import { publishArchive } from "./pack.js";

/**
 * An entry without a manifest may live on the desktop. Never walk or include its
 * whole folder. Stage only the accepted module graph, project assets and new edits.
 */
export async function copySourceEntry(
  directory: string,
  entry: string,
  output: string,
  accepted: ProjectEvaluation,
  drafts: ReadonlyMap<string, string | null>,
  check: () => Promise<void>,
) {
  const root = await realpath(directory);
  const paths = new Set<string>();
  const add = (absolute: string, required: boolean) => {
    const path = relative(root, absolute).split(sep).join("/");
    const outside = isAbsolute(path) || path === ".." || path.startsWith("../");
    if (!required && (outside || path.split("/").some(omitName))) return;
    checkPath(path);
    if (path === SOURCE_PROJECT_MANIFEST) invalid("choose a source entry in a project with its own manifest");
    paths.add(path);
  };
  const entryPath = await realpath(entry);
  add(entryPath, true);
  for (const read of accepted.reads) if (read.sha256 !== null) add(read.realPath, false);
  for (const [file, text] of drafts) if (text !== null) add(file, true);
  const assetRoot = await realpath(accepted.frame.assetBaseDir ?? root);
  for (const sample of accepted.frame.snapshot.samples) {
    if (isAbsolute(sample.assetUri)) invalid("use a project-relative sample path before saving a copy");
    add(resolve(assetRoot, sample.assetUri), true);
  }
  const temp = await mkdtemp(join(tmpdir(), "oxitone-entry-copy-"));
  try {
    let bytes = 0;
    let count = 0;
    for (const path of paths) {
      const file = join(root, path);
      const destination = join(temp, path);
      const draft = drafts.get(file);
      if (draft === null) continue;
      await mkdir(dirname(destination), { recursive: true });
      if (draft !== undefined) {
        bytes += Buffer.byteLength(draft);
        checkCount(++count, 0, bytes);
        await writeFile(destination, draft, { flag: "wx", mode: 0o600 });
      } else {
        const before = await lstat(file);
        if (!before.isFile() || before.nlink !== 1 || (await realpath(file)).normalize("NFC") !== file.normalize("NFC"))
          invalid("source inputs must be ordinary files inside the project: " + path);
        bytes += before.size;
        checkCount(++count, 0, bytes);
        await copyFile(file, destination, constants.COPYFILE_EXCL);
        if (identity(await lstat(file)) !== identity(before)) changed("Source input changed during copy: " + path);
      }
    }
    const manifest = {
      formatVersion: SOURCE_PROJECT_FORMAT_VERSION,
      entry: relative(root, entryPath).split(sep).join("/"),
    };
    await writeFile(join(temp, SOURCE_PROJECT_MANIFEST), JSON.stringify(manifest, null, 2) + "\n", { flag: "wx" });
    await publishArchive(temp, output, { check });
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}
