import { lstat, mkdir, realpath, stat } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { generatedPath, insideOrEqual } from "./source-tree.js";

const inside = (root: string, path: string) => {
  const rel = relative(root, path);
  return rel !== "" && rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel);
};

export interface OwnedSource {
  readonly path: string;
  readonly realPath: string;
}

export interface SourceOwnershipOptions {
  readonly saveRoot?: string;
  readonly exclude?: readonly string[];
  readonly manifestPath?: string;
}

function reject(path: string, reason: string): never {
  throw new OxitoneError(ErrorCode.EditNotRepresentable, reason, { details: { path, reason: "SourceReadOnly" } });
}

/** Explicit project file ownership, not an OS security sandbox. Does not grant writes to dependencies. */
export class SourceOwnership {
  private readonly files = new Map<string, OwnedSource>();
  private readonly created = new Set<string>();
  private constructor(
    private readonly roots: readonly OwnedSource[],
    private readonly saveRoot?: OwnedSource,
    private readonly excludedPaths: readonly { path: string; realPath?: string }[] = [],
    private readonly manifestPath?: string,
  ) {}

  private static async validateDirectory(input: string, label: string): Promise<OwnedSource> {
    const path = resolve(input);
    const realPath = await realpath(path);
    if (generatedPath(path) || generatedPath(realPath))
      reject(path, `dependency or generated directory cannot be a ${label}`);
    if (!(await stat(realPath)).isDirectory()) reject(path, `${label} must be a directory`);
    return { path, realPath };
  }

  static async open(
    sourceRoots: readonly string[],
    files: readonly string[],
    options: SourceOwnershipOptions = {},
  ): Promise<SourceOwnership> {
    if (sourceRoots.length === 0)
      throw new OxitoneError(ErrorCode.InvalidProject, "at least one source root is required");
    const roots: OwnedSource[] = [];
    for (const input of sourceRoots) roots.push(await SourceOwnership.validateDirectory(input, "source root"));
    const saveRoot = options.saveRoot
      ? await SourceOwnership.validateDirectory(options.saveRoot, "save root")
      : undefined;
    const excludedPaths: { path: string; realPath?: string }[] = [];
    for (const input of options.exclude ?? []) {
      const path = resolve(input);
      let realPath: string | undefined;
      try {
        realPath = await realpath(path);
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      }
      excludedPaths.push(realPath === undefined ? { path } : { path, realPath });
    }
    const manifestPath = options.manifestPath ? resolve(options.manifestPath) : undefined;
    const ownership = new SourceOwnership(roots, saveRoot, excludedPaths, manifestPath);
    for (const input of files) {
      const file = await ownership.inspect(input);
      if ([...ownership.files.values()].some((other) => other.realPath === file.realPath))
        reject(file.path, "duplicate aliases of one source file are not editable");
      ownership.files.set(file.path, Object.freeze(file));
    }
    return ownership;
  }

  /** Stage only inspected paths. A cancelled disk read cannot grant ownership or replace a prior alias. */
  async stageDiscovery(inputs: Iterable<string>) {
    const owners = new Map([...this.files.values()].map((file) => [file.realPath, file.path]));
    const staged: OwnedSource[] = [];
    for (const path of inputs) {
      try {
        const file = await this.inspect(path);
        const previous = this.files.get(file.path);
        if (previous && file.realPath !== previous.realPath) continue;
        if (owners.has(file.realPath) && owners.get(file.realPath) !== file.path) continue;
        owners.set(file.realPath, file.path);
        staged.push(file);
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code === "ENOENT") continue;
        if (!OxitoneError.isOxitoneError(error) || error.code !== ErrorCode.EditNotRepresentable) throw error;
      }
    }
    return {
      paths: staged.map((file) => file.path),
      commit: (present: ReadonlyMap<string, string>) => {
        for (const file of staged) {
          if (!present.has(file.path)) continue;
          this.files.set(file.path, Object.freeze(file));
          this.created.delete(file.path);
        }
      },
    };
  }

  private isExcluded(path: string, realPath?: string): boolean {
    return this.excludedPaths.some(
      (entry) =>
        insideOrEqual(entry.path, path) ||
        (realPath !== undefined && entry.realPath !== undefined && insideOrEqual(entry.realPath, realPath)),
    );
  }

  private async inspect(input: string): Promise<OwnedSource> {
    const path = resolve(input);
    const isManifest = this.manifestPath !== undefined && path === this.manifestPath;
    if (!isManifest && (!/\.(?:ts|mts)$/.test(path) || /\.d\.(?:ts|mts)$/.test(path)))
      reject(path, "only TypeScript ESM authoring files are editable");
    if (generatedPath(path) || this.isExcluded(path))
      reject(path, "dependency, excluded, and generated paths are read-only");
    const realPath = await realpath(path);
    if (generatedPath(realPath) || this.isExcluded(path, realPath))
      reject(path, "source resolves into an excluded, dependency, or generated directory");
    const allowedRoots = isManifest && this.saveRoot ? [...this.roots, this.saveRoot] : this.roots;
    const root = allowedRoots
      .filter((candidate) => inside(candidate.path, path) && inside(candidate.realPath, realPath))
      .sort((a, b) => b.path.length - a.path.length)[0];
    if (!root) reject(path, "source is outside the enrolled project roots");
    if ((await realpath(root.path)) !== root.realPath) reject(path, "source root was relocated");
    const info = await stat(realPath);
    if (!info.isFile() || info.nlink !== 1) reject(path, "source must be an ordinary file without hard-link aliases");
    // A nested package must be separately enrolled as a source root, even under a monorepo root.
    for (let parent = dirname(realPath); parent !== root.realPath; parent = dirname(parent)) {
      try {
        await lstat(resolve(parent, "package.json"));
        reject(path, "nested package is not an enrolled source root");
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      }
    }
    return { path, realPath };
  }

  /** Recheck the actual path before accepting a candidate and again before eventual publication. */
  async assertRoot(input: string): Promise<string> {
    const path = resolve(input);
    const root = this.saveRoot?.path === path ? this.saveRoot : this.roots.find((candidate) => candidate.path === path);
    if (!root || (await realpath(path)) !== root.realPath) reject(path, "save root is not an enrolled project root");
    return root.realPath;
  }

  /** Recheck the actual path before accepting a candidate and again before eventual publication. */
  async assertWritable(input: string): Promise<OwnedSource> {
    const path = resolve(input);
    const owned = this.files.get(path);
    if (!owned) reject(path, "file is not enrolled in this document session");
    if (this.created.has(path)) {
      const current = await this.assertCreationTarget(path);
      if (current.realPath !== owned.realPath) reject(path, "source parent changed since enrollment");
      return { ...owned };
    }
    const current = await this.inspect(path);
    if (current.realPath !== owned.realPath) reject(path, "source link target changed since enrollment");
    return { ...owned };
  }

  /** Mark an enrolled file as absent on disk (after Save deletes it) so Undo/Redo and re-creation work. */
  markAbsent(input: string): void {
    const path = resolve(input);
    if (this.files.has(path)) this.created.add(path);
  }

  /** Validate and create an owned directory inside an enrolled source root. */
  async createDirectory(input: string): Promise<OwnedSource> {
    const path = resolve(input);
    if (generatedPath(path) || this.isExcluded(path)) {
      reject(path, "dependency, excluded, and generated paths are read-only");
    }
    const root = this.roots
      .filter((candidate) => inside(candidate.path, path))
      .sort((a, b) => b.path.length - a.path.length)[0];
    if (!root || (await realpath(root.path)) !== root.realPath) {
      reject(path, "directory is outside the enrolled project roots");
    }
    const rel = relative(root.path, path);
    const parts = rel.split(/[\\/]/).filter(Boolean);
    let current = root.path;
    let currentReal = root.realPath;
    for (const part of parts) {
      current = join(current, part);
      if (this.isExcluded(current)) reject(current, "directory enters an excluded path");
      try {
        const info = await lstat(current);
        if (info.isSymbolicLink() || !info.isDirectory()) {
          reject(current, "path component is not an ordinary directory");
        }
        currentReal = await realpath(current);
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
        await mkdir(current, { mode: 0o755 });
        currentReal = await realpath(current);
      }
      if (currentReal !== root.realPath && !inside(root.realPath, currentReal)) {
        reject(current, "directory escapes the enrolled project root");
      }
      try {
        await lstat(join(currentReal, "package.json"));
        reject(current, "nested package is not an enrolled source root");
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      }
    }
    return { path, realPath: currentReal };
  }

  /** Enroll a validated new path so an unsaved module can already participate in evaluation. */
  async enroll(input: string, assertCurrent: () => void = () => {}): Promise<OwnedSource> {
    const owned = await this.assertCreatable(input);
    assertCurrent();
    if ([...this.files.values()].some((file) => file.path !== owned.path && file.realPath === owned.realPath))
      reject(input, "duplicate source aliases are not editable");
    this.files.set(owned.path, Object.freeze(owned));
    this.created.add(owned.path);
    return { ...owned };
  }

  /** Validate a new authoring path without enrolling a dependency or symlink. */
  async assertCreatable(input: string): Promise<OwnedSource> {
    const owned = await this.assertCreationTarget(input);
    if (this.files.has(owned.path) && !this.created.has(owned.path))
      reject(input, "source already belongs to this document");
    try {
      await lstat(owned.path);
      reject(input, "source file already exists");
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
    return owned;
  }

  /** Recovery validates existing sources against the enrolled roots before discovery reads text. */
  async assertRecoverySource(input: string): Promise<OwnedSource> {
    return this.inspect(input);
  }

  /** Revalidate a creation/deletion journal target, including after a service restart. */
  async assertCreationTarget(input: string): Promise<OwnedSource> {
    const owned = await this.assertCreationParent(input);
    try {
      const info = await lstat(owned.path);
      if (!info.isFile() || info.nlink !== 1)
        reject(owned.path, "created source must be an ordinary file without links");
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
    return owned;
  }

  /** Validate a staging directory without following a possibly interrupted publication link. */
  async assertCreationParent(input: string): Promise<OwnedSource> {
    const path = resolve(input);
    const isManifest = this.manifestPath !== undefined && path === this.manifestPath;
    if (!isManifest && (!/\.(?:ts|mts)$/.test(path) || /\.d\.(?:ts|mts)$/.test(path)))
      reject(path, "only TypeScript ESM authoring files are editable");
    if (generatedPath(path) || this.isExcluded(path))
      reject(path, "dependency, excluded, and generated paths are read-only");
    const allowedRoots = isManifest && this.saveRoot ? [...this.roots, this.saveRoot] : this.roots;
    const root = allowedRoots
      .filter((candidate) => inside(candidate.path, path))
      .sort((a, b) => b.path.length - a.path.length)[0];
    if (!root || (await realpath(root.path)) !== root.realPath)
      reject(path, "source is outside the enrolled project roots");
    const parent = resolve(dirname(path));
    const parentReal = await realpath(parent);
    if (
      generatedPath(parentReal) ||
      this.isExcluded(path, join(parentReal, basename(path))) ||
      (parentReal !== root.realPath && !inside(root.realPath, parentReal))
    )
      reject(path, "new source parent is outside the enrolled project root");
    for (let directory = parentReal; directory !== root.realPath; directory = dirname(directory)) {
      try {
        await lstat(join(directory, "package.json"));
        reject(path, "nested package is not an enrolled source root");
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      }
    }
    return { path, realPath: join(parentReal, basename(path)) };
  }
}
