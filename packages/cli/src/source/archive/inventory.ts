import { lstat, readdir, realpath } from "node:fs/promises";
import { join, relative, sep } from "node:path";
import { parseProjectManifestText, resolveSourceProject } from "../files/project-config.js";
import { ProjectPackages } from "./plugins.js";
import { checkCount, checkPath, invalid, reservedName, type ArchiveEntry } from "./format.js";
import { changed, fileChunks, identity, openFile } from "./io.js";

export interface SourceEntry extends ArchiveEntry {
  readonly identity: string;
  readonly draft?: Buffer;
}

/** Apply accepted source buffers only for Save a Copy. Assets are streamed from the original project. */
export function withDrafts(root: string, entries: SourceEntry[], drafts: ReadonlyMap<string, string | null>) {
  const result = new Map(entries.map((entry) => [entry.path, entry]));
  for (const [name, text] of drafts) {
    const path = relative(root, name).split(sep).join("/");
    checkPath(path);
    if (text === null) result.delete(path);
    else {
      const draft = Buffer.from(text);
      const entry = result.get(path);
      result.set(path, { path, kind: entry?.kind ?? "file", bytes: draft.length, identity: "", draft });
    }
  }
  return [...result.values()];
}

/** Stable byte order, including explicit empty directories. Never follow a project link. */
export async function inventory(root: string, drafts?: ReadonlyMap<string, string | null>): Promise<SourceEntry[]> {
  const project = await resolveSourceProject(root);
  const manifest = join(root, "oxitone.json");
  const draft = drafts?.get(manifest);
  if (draft === null) invalid("the manifest cannot be deleted");
  const packages = new ProjectPackages(
    draft === undefined ? project.config : parseProjectManifestText(draft, manifest),
  );
  const entries: SourceEntry[] = [];
  let length = 0;
  let bytes = 0;
  const visit = async (prefix: string) => {
    const folder = join(root, prefix);
    if ((await realpath(folder)) !== folder) changed("Project directory moved during pack");
    const children = await readdir(folder, { encoding: "buffer" });
    for (const raw of children.sort(Buffer.compare)) {
      // Bun can return plain Uint8Array for encoding: "buffer".
      const name = Buffer.from(raw).toString("utf8");
      if (!Buffer.from(name).equals(raw)) invalid("filenames must be UTF-8");
      if (reservedName(name)) continue;
      const path = prefix ? prefix + "/" + name : name;
      const selection = packages.select(path);
      if (selection === "skip") continue;
      const absolute = join(root, path);
      const info = await lstat(absolute);
      if (name.toLowerCase() === ".oxitone-source-save") {
        if (!info.isDirectory() || (await readdir(absolute)).length)
          changed("Project has an active save or unrecovered journal. Open the source project before packing.");
        continue;
      }
      checkPath(path, true);
      if (selection === "directory" && !info.isDirectory())
        invalid("declared plugin search path must be an ordinary directory: " + path);
      if (!info.isDirectory() && !(info.isFile() && info.nlink === 1))
        invalid("links and special files cannot be packed: " + path);
      const kind = info.isDirectory() ? "directory" : info.mode & 0o111 ? "executable" : "file";
      const size = kind === "directory" ? 0 : info.size;
      bytes += size;
      length += 12 + raw.length;
      checkCount(entries.length + 1, length, bytes);
      entries.push({ path, kind, bytes: size, identity: identity(info) });
      if (kind === "directory") await visit(path);
    }
  };
  await visit("");
  const paths = new Set(entries.map((entry) => entry.path));
  if (!paths.has("oxitone.json")) invalid("pack a source directory containing oxitone.json");
  for (const required of [project.entry, ...project.sourceRoots]) {
    const path = relative(root, required).split(sep).join("/");
    if (path && !paths.has(path)) invalid("entry or source root would be omitted: " + path);
  }
  return entries;
}

export async function* projectBytes(root: string, entries: readonly SourceEntry[]) {
  for (const entry of entries) {
    if (entry.kind === "directory") continue;
    if (entry.draft) {
      if (entry.draft.length) yield entry.draft;
      continue;
    }
    const path = join(root, entry.path);
    if ((await realpath(path)) !== path) changed("Project file was redirected: " + path);
    const file = await openFile(path);
    try {
      if (identity(await file.stat()) !== entry.identity) changed("Project file changed: " + path);
      yield* fileChunks(file, 0, entry.bytes);
      if (identity(await file.stat()) !== entry.identity) changed("Project file changed: " + path);
    } finally {
      await file.close();
    }
  }
}

export async function verifyInventory(
  root: string,
  entries: readonly SourceEntry[],
  drafts?: ReadonlyMap<string, string | null>,
): Promise<void> {
  const current = await inventory(root, drafts);
  if (
    current.length !== entries.length ||
    current.some((entry, index) => entry.path !== entries[index]!.path || entry.identity !== entries[index]!.identity)
  )
    changed("Source project changed during pack");
}
