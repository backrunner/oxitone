import { readdirSync, rmSync } from "node:fs";
import { mkdtemp, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { invalid, isOxi } from "./format.js";
import { extractArchive } from "./extract.js";
import { publishArchive } from "./pack.js";

export class ArchiveSession {
  private closed = false;
  /** Directory changes and package tasks can also require saving, independent of source edits. */
  dirty = false;

  private constructor(
    readonly path: string,
    readonly root: string,
    private digest: string,
  ) {}

  static async open(input: string): Promise<ArchiveSession> {
    const path = resolve(input);
    const root = await mkdtemp(join(await realpath(tmpdir()), "oxitone-oxi-"));
    try {
      const digest = await extractArchive(path, root);
      return new ArchiveSession(path, root, digest);
    } catch (error) {
      await rm(root, { recursive: true, force: true });
      throw error;
    }
  }

  async checkCopyDestination(output: string): Promise<void> {
    // The named folder may not exist yet. Resolve its nearest ancestor to cover symlink aliases.
    let parent = dirname(resolve(output));
    while (true) {
      try {
        const real = await realpath(parent);
        if (real === this.root || real.startsWith(this.root + sep))
          invalid("choose a destination outside this temporary .oxi working directory");
        return;
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT" || dirname(parent) === parent) throw error;
        parent = dirname(parent);
      }
    }
  }

  async publish(check: () => Promise<void>): Promise<void> {
    this.dirty = true;
    this.digest = await publishArchive(this.root, this.path, { digest: this.digest, check });
    this.dirty = false;
  }

  close(): void {
    if (this.closed) return;
    this.closed = true;
    // Never erase a journal that a failed or interrupted source transaction may still need.
    try {
      if (readdirSync(join(this.root, ".oxitone-source-save")).length > 0) {
        console.error("Preserved project recovery files in " + this.root);
        return;
      }
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
    rmSync(this.root, { recursive: true, force: true });
  }
}

export async function withSourceDirectory<T>(input: string, run: (path: string) => Promise<T>): Promise<T> {
  if (!isOxi(input)) return run(input);
  const session = await ArchiveSession.open(input);
  try {
    return await run(session.root);
  } finally {
    session.close();
  }
}

export function requireUnpacked(input: string, command: string): void {
  if (isOxi(input)) invalid(`Run oxitone unpack first. ${command} requires a persistent source directory.`);
}
