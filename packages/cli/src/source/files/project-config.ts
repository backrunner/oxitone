import { lstat, readFile, realpath, stat } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import {
  ErrorCode,
  OxitoneError,
  SOURCE_PROJECT_FORMAT_VERSION,
  sourceProjectConfigSchema,
  type SourceProjectConfig,
} from "@oxitone/protocol";

export const SOURCE_PROJECT_MANIFEST = "oxitone.json";
const MAX_MANIFEST_BYTES = 1024 * 1024;

export interface ResolvedSourceProject {
  readonly entry: string;
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
  readonly exclude: readonly string[];
  readonly manifestPath?: string;
  readonly config?: SourceProjectConfig;
}

function insideOrEqual(root: string, candidate: string): boolean {
  const rel = relative(root, candidate);
  return rel === "" || (rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel));
}

function strictlyInside(root: string, candidate: string): boolean {
  const rel = relative(root, candidate);
  return rel !== "" && rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel);
}

async function exists(path: string): Promise<boolean> {
  try {
    await lstat(path);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
}

export function parseProjectManifestText(text: string, manifestPath: string): SourceProjectConfig {
  if (Buffer.byteLength(text) > MAX_MANIFEST_BYTES)
    throw new OxitoneError(ErrorCode.BudgetExceeded, "oxitone.json exceeds 1 MiB");
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (cause) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid JSON in project manifest: ${manifestPath}`, {
      cause,
      details: { path: manifestPath },
    });
  }
  if (
    typeof raw === "object" &&
    raw !== null &&
    "formatVersion" in raw &&
    (raw as { formatVersion?: unknown }).formatVersion !== SOURCE_PROJECT_FORMAT_VERSION
  ) {
    throw new OxitoneError(
      ErrorCode.ProtocolVersionUnsupported,
      `unsupported oxitone.json formatVersion: ${String((raw as { formatVersion?: unknown }).formatVersion)}`,
      { details: { path: manifestPath } },
    );
  }
  const parsed = sourceProjectConfigSchema.safeParse(raw);
  if (!parsed.success) {
    const issue = parsed.error.issues[0];
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      `invalid oxitone.json${issue ? ` at ${issue.path.join(".") || "root"}: ${issue.message}` : ""}`,
      { details: { path: manifestPath } },
    );
  }
  return parsed.data;
}

function layout(config: SourceProjectConfig, root: string): string {
  const entry = resolve(root, config.entry);
  const paths = (items: string[]) => [...new Set(items.map((item) => resolve(root, item)))].sort();
  return JSON.stringify([entry, paths(config.sourceRoots ?? [dirname(entry)]), paths(config.exclude ?? [])]);
}

/** A running document cannot silently evaluate one entry while saving a different entry or ownership boundary. */
export function checkManifestLayout(files: ReadonlyMap<string, string>, root: string, original: SourceProjectConfig) {
  const path = join(root, SOURCE_PROJECT_MANIFEST);
  const text = files.get(path);
  if (text === undefined || layout(parseProjectManifestText(text, path), root) !== layout(original, root))
    throw new OxitoneError(
      ErrorCode.EditScopeConflict,
      "Project entry, sourceRoots or exclude changed. Reopen the project to change its source layout.",
      { details: { path } },
    );
}

async function loadManifest(manifestPath: string): Promise<ResolvedSourceProject> {
  const resolved = resolve(manifestPath);
  const info = await lstat(resolved).catch((cause) => {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `cannot read project manifest: ${resolved}`, {
      cause,
      details: { path: resolved },
    });
  });
  if (!info.isFile() || info.size > MAX_MANIFEST_BYTES) {
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      `project manifest must be an ordinary file <= 1 MiB: ${resolved}`,
      {
        details: { path: resolved },
      },
    );
  }
  const config = parseProjectManifestText(await readFile(resolved, "utf8"), resolved);
  const projectRoot = dirname(resolved);
  const realRoot = await realpath(projectRoot);
  const entry = resolve(projectRoot, config.entry);
  const entryStat = await stat(entry).catch((cause) => {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `project entry does not exist: ${entry}`, {
      cause,
      details: { path: entry },
    });
  });
  if (!entryStat.isFile()) {
    throw new OxitoneError(ErrorCode.InvalidProject, `project entry must be a file: ${entry}`, {
      details: { path: entry },
    });
  }
  const realEntry = await realpath(entry);
  if (!strictlyInside(realRoot, realEntry)) {
    throw new OxitoneError(ErrorCode.EditNotRepresentable, "project entry must remain inside projectRoot", {
      details: { path: entry },
    });
  }
  const rawRoots = config.sourceRoots ? config.sourceRoots.map((item) => resolve(projectRoot, item)) : [dirname(entry)];
  const sourceRoots: string[] = [];
  for (const candidate of new Set(rawRoots)) {
    const rootStat = await stat(candidate).catch((cause) => {
      throw new OxitoneError(ErrorCode.AssetUnavailable, `sourceRoot does not exist: ${candidate}`, {
        cause,
        details: { path: candidate },
      });
    });
    if (!rootStat.isDirectory()) {
      throw new OxitoneError(ErrorCode.InvalidProject, `sourceRoot must be a directory: ${candidate}`, {
        details: { path: candidate },
      });
    }
    const realCandidate = await realpath(candidate);
    if (!insideOrEqual(realRoot, realCandidate)) {
      throw new OxitoneError(ErrorCode.EditNotRepresentable, "sourceRoot cannot escape projectRoot", {
        details: { path: candidate },
      });
    }
    sourceRoots.push(candidate);
  }
  const exclude: string[] = [];
  for (const item of new Set(config.exclude ?? [])) {
    const candidate = resolve(projectRoot, item);
    if (!strictlyInside(projectRoot, candidate)) {
      throw new OxitoneError(ErrorCode.EditNotRepresentable, "exclude path cannot escape projectRoot", {
        details: { path: candidate },
      });
    }
    if (await exists(candidate)) {
      const realExcluded = await realpath(candidate);
      if (!strictlyInside(realRoot, realExcluded)) {
        throw new OxitoneError(ErrorCode.EditNotRepresentable, "exclude symlink escapes projectRoot", {
          details: { path: candidate },
        });
      }
    }
    exclude.push(candidate);
  }
  if (!sourceRoots.some((root) => strictlyInside(root, entry))) {
    throw new OxitoneError(ErrorCode.InvalidProject, "project entry must live inside an enrolled sourceRoot", {
      details: { path: entry },
    });
  }
  if (exclude.some((item) => insideOrEqual(item, entry))) {
    throw new OxitoneError(ErrorCode.InvalidProject, "project entry cannot be excluded", {
      details: { path: entry },
    });
  }
  return { entry, projectRoot, sourceRoots, exclude, manifestPath: resolved, config };
}

async function findEnclosingManifest(filePath: string): Promise<string | undefined> {
  let directory = dirname(resolve(filePath));
  while (true) {
    const manifest = join(directory, SOURCE_PROJECT_MANIFEST);
    if (await exists(manifest)) return manifest;
    if (await exists(join(directory, "package.json"))) return undefined;
    const parent = dirname(directory);
    if (parent === directory) return undefined;
    directory = parent;
  }
}

/** Resolve a directory, oxitone.json manifest, or TS/JS entry file into its source project layout. */
export async function resolveSourceProject(input: string): Promise<ResolvedSourceProject> {
  const path = resolve(input);
  let info;
  try {
    info = await stat(path);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      // Missing files are validated later by ProjectDocument/ownership with their existing error codes.
      const fallbackRoot = dirname(path);
      return { entry: path, projectRoot: fallbackRoot, sourceRoots: [fallbackRoot], exclude: [] };
    }
    throw error;
  }
  if (info.isDirectory()) {
    const manifest = join(path, SOURCE_PROJECT_MANIFEST);
    if (!(await exists(manifest))) {
      throw new OxitoneError(
        ErrorCode.AssetUnavailable,
        `directory does not contain ${SOURCE_PROJECT_MANIFEST}: ${path}`,
        { details: { path } },
      );
    }
    return loadManifest(manifest);
  }
  if (basename(path) === SOURCE_PROJECT_MANIFEST) return loadManifest(path);
  const enclosing = await findEnclosingManifest(path);
  if (enclosing) {
    const manifest = await loadManifest(enclosing);
    const realFile = await realpath(path);
    const realRoots = await Promise.all(manifest.sourceRoots.map((root) => realpath(root)));
    const realExcludes = (
      await Promise.all(manifest.exclude.map(async (item) => ((await exists(item)) ? realpath(item) : undefined)))
    ).filter((item): item is string => item !== undefined);
    const owned =
      realRoots.some((root) => strictlyInside(root, realFile)) &&
      !realExcludes.some((item) => insideOrEqual(item, realFile));
    if (owned) return { ...manifest, entry: path };
  }
  const fallbackRoot = dirname(path);
  return { entry: path, projectRoot: fallbackRoot, sourceRoots: [fallbackRoot], exclude: [] };
}

/** Resolve directory or oxitone.json to a source project if present; otherwise return undefined. */
export async function tryResolveSourceManifest(input: string): Promise<ResolvedSourceProject | undefined> {
  const path = resolve(input);
  try {
    const info = await stat(path);
    if (info.isDirectory()) {
      const manifest = join(path, SOURCE_PROJECT_MANIFEST);
      if (await exists(manifest)) return await loadManifest(manifest);
      return undefined;
    }
    if (basename(path) === SOURCE_PROJECT_MANIFEST) return await loadManifest(path);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return undefined;
    throw error;
  }
  return undefined;
}
