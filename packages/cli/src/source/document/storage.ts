import { realpath } from "node:fs/promises";
import { dirname, join, relative, resolve, sep } from "node:path";
import { type SourceProjectConfig } from "@oxitone/protocol";
import { ArchiveSession } from "../archive/session.js";
import { invalid, isOxi } from "../archive/format.js";
import { publishArchive } from "../archive/pack.js";
import { copySourceEntry } from "../archive/entry-copy.js";
import { projectSourceFiles } from "../files/project-files.js";
import { resolveSourceProject } from "../files/project-config.js";
import { assertSourceProjectCompatibility } from "../files/project-compatibility.js";
import { SourceOwnership } from "../files/ownership.js";
import { scanSourceTree, type SourceDirectories } from "../files/source-tree.js";
import { checkSourceReads } from "../files/read-set.js";
import { SourceSaveStore } from "../save/source-save.js";
import { imageHash, prepareImages } from "../save/save-journal.js";
import { projectSaveFiles, readProjectDisk } from "../files/project-disk.js";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import type { ProjectDocumentOptions } from "./project-document.js";

interface Publication {
  readonly accepted: ProjectEvaluation;
  readonly files: Map<string, string>;
  readonly disk: Map<string, string>;
  readonly removed: Set<string>;
  readonly check: () => void;
}

/** Own the working directory and the distinct durable destination of a single-file document. */
export class DocumentStorage {
  private constructor(
    readonly options: ProjectDocumentOptions,
    readonly ownership: SourceOwnership,
    readonly store: SourceSaveStore,
    readonly initial: Map<string, string>,
    readonly manifest: SourceProjectConfig | undefined,
    readonly archive: ArchiveSession | undefined,
    readonly exclude: readonly string[],
    public directories: SourceDirectories,
  ) {}

  static async open(options: ProjectDocumentOptions): Promise<DocumentStorage> {
    if (isOxi(options.entry) && (options.projectRoot || options.sourceRoots))
      invalid("a .oxi project defines its own root and source roots");
    const archive = isOxi(options.entry) ? await ArchiveSession.open(options.entry) : undefined;
    try {
      const resolved = await resolveSourceProject(archive?.root ?? options.entry);
      const entry = resolved.entry;
      const root = resolve(options.projectRoot ?? resolved.projectRoot);
      const roots = options.sourceRoots
        ? options.sourceRoots.map((item) => resolve(item))
        : options.projectRoot
          ? [root]
          : [...resolved.sourceRoots];
      const exclude = options.projectRoot || options.sourceRoots ? [] : [...resolved.exclude];
      const manifestPath =
        resolved.manifestPath && dirname(resolved.manifestPath) === root ? resolved.manifestPath : undefined;
      const manifest = manifestPath ? resolved.config : undefined;
      assertSourceProjectCompatibility(root, manifest);
      const ownershipOptions = { saveRoot: root, exclude, ...(manifestPath ? { manifestPath } : {}) };
      // Recover before discovery: a prepared journal can remove or restore whole source files.
      await SourceSaveStore.open(root, await SourceOwnership.open(roots, [], ownershipOptions));
      const { ownership, files, directories } = await projectSourceFiles(roots, ownershipOptions);
      await ownership.assertWritable(entry);
      const store = await SourceSaveStore.open(root, ownership);
      const readPaths = [
        ...(options.readPaths ?? []),
        ...(resolved.manifestPath && !files.has(resolved.manifestPath) ? [resolved.manifestPath] : []),
      ];
      return new DocumentStorage(
        { ...options, entry, projectRoot: root, sourceRoots: roots, readPaths },
        ownership,
        store,
        files,
        manifest,
        archive,
        exclude,
        directories,
      );
    } catch (error) {
      archive?.close();
      throw error;
    }
  }

  async readDisk(
    files: ReadonlyMap<string, string>,
    disk: ReadonlyMap<string, string>,
    removed: ReadonlySet<string>,
    check: () => void,
  ) {
    const tree = await scanSourceTree(this.options.sourceRoots!, this.exclude);
    check();
    const added = await this.ownership.stageDiscovery(
      [...tree.candidates].filter((path) => !disk.has(path) && !files.has(path) && !removed.has(path)),
    );
    check();
    const external = await readProjectDisk(files, disk, check, [...removed, ...added.paths]);
    check();
    return {
      ...external,
      commitDiscovery: () => {
        check();
        added.commit(external.disk);
        this.directories = tree.directories;
      },
    };
  }

  async save({ accepted, files, disk, removed, check }: Publication): Promise<void> {
    const changes = projectSaveFiles(files, disk);
    if (changes.length) {
      await this.store.save({ files: changes, reads: accepted.reads, assertCurrent: check });
      // The working tree can be ahead of the archive after a failed replacement. Retain its
      // exact baseline for retry, and leave the document dirty until the archive is durable.
      if (this.archive) this.archive.dirty = true;
      disk.clear();
      for (const [path, text] of files) {
        disk.set(path, text);
        removed.delete(path);
      }
      for (const file of changes) {
        if (file.text === null) {
          accepted.reads = accepted.reads.filter((read) => read.path !== file.path);
          this.ownership.markAbsent(file.path);
        } else {
          const owned = await this.ownership.assertWritable(file.path);
          accepted.reads = accepted.reads.map((read) =>
            read.realPath === owned.realPath ? { ...read, sha256: imageHash(file.text) } : read,
          );
        }
      }
    }
    await this.archive?.publish(async () => {
      await checkSourceReads(accepted.reads);
      check();
    });
  }

  async copy(path: string, { accepted, files, disk, check }: Publication): Promise<void> {
    await this.archive?.checkCopyDestination(path);
    const root = this.options.projectRoot!;
    const changes = projectSaveFiles(files, disk);
    const drafts = new Map<string, string | null>();
    for (const image of changes.length ? await prepareImages(changes, this.ownership) : [])
      drafts.set(image.realPath, image.after);
    const verify = async () => {
      await checkSourceReads(accepted.reads);
      check();
    };
    if (!this.manifest) return copySourceEntry(root, this.options.entry, resolve(path), accepted, drafts, verify);
    // Opening a secondary song.ts in a multi-entry project must produce a
    // copy that plays that song, without modifying the directory manifest.
    if (resolve(root, this.manifest.entry) !== this.options.entry) {
      const manifest = join(root, "oxitone.json");
      const active = JSON.parse(files.get(manifest) ?? JSON.stringify(this.manifest)) as SourceProjectConfig;
      const entry = relative(root, this.options.entry).split(sep).join("/");
      drafts.set(await realpath(manifest), JSON.stringify({ ...active, entry }, null, 2) + "\n");
    }
    await publishArchive(root, resolve(path), { drafts, check: verify });
  }
}
