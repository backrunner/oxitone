import { realpathSync } from "node:fs";
import { readFile, realpath, stat } from "node:fs/promises";
import { join, resolve } from "node:path";
import {
  openOxp,
  readOxpDeclarativeUi,
  readOxpManifestFast,
  resolveProjectOxpDependencies,
  selectOxpTarget,
} from "@oxitone/oxp";
import {
  ErrorCode,
  OxitoneError,
  SOURCE_PROJECT_FORMAT_VERSION,
  pluginUiManifestSchema,
  sourceProjectConfigSchema,
  type EngineOptions,
  type PluginUiManifest,
  type RegisterOxpOptions,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import { captureSourceReads, type SourceRead } from "../files/read-set.js";
import { SOURCE_PROJECT_MANIFEST } from "../files/project-config.js";

export function canonicalPathSync(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    return resolve(path);
  }
}

export async function canonicalPath(path: string): Promise<string> {
  try {
    return await realpath(path);
  } catch {
    return resolve(path);
  }
}

function parseProjectManifestText(text: string, manifestPath: string): SourceProjectConfig {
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

export async function readManifestConfig(
  projectRoot: string,
  files?: ReadonlyMap<string, string>,
): Promise<{ config?: SourceProjectConfig; manifestPath?: string; reads: SourceRead[] }> {
  const manifestPath = join(projectRoot, SOURCE_PROJECT_MANIFEST);
  const inMemory = files?.get(manifestPath);
  if (inMemory !== undefined) {
    return { config: parseProjectManifestText(inMemory, manifestPath), manifestPath, reads: [] };
  }
  try {
    const info = await stat(manifestPath);
    if (!info.isFile()) return { reads: [] };
    const reads = await captureSourceReads([manifestPath]);
    const text = await readFile(manifestPath, "utf8");
    return { config: parseProjectManifestText(text, manifestPath), manifestPath, reads };
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return { reads: [] };
    throw error;
  }
}

export interface ManifestOxpResolution {
  oxpPlugins: RegisterOxpOptions[];
  pluginUis: PluginUiManifest[];
  policy?: NonNullable<EngineOptions["allowPlugins"]>;
  loadBuiltins?: boolean;
  reads: SourceRead[];
}

/** Resolve declared `oxitone.json` `plugins.dependencies` and extract bundled declarative UIs. */
export async function resolveManifestOxpPlugins(
  projectRoot: string,
  files?: ReadonlyMap<string, string>,
): Promise<ManifestOxpResolution> {
  const { config, reads } = await readManifestConfig(projectRoot, files);
  if (!config?.plugins) return { oxpPlugins: [], pluginUis: [], reads };
  const resolved = await resolveProjectOxpDependencies(projectRoot, config);
  const oxpPlugins: RegisterOxpOptions[] = [];
  const pluginUis: PluginUiManifest[] = [];
  for (const dep of resolved) {
    oxpPlugins.push(dep.registerOptions);
    if (dep.manifest.ui?.declarative) {
      try {
        const pkg = await openOxp(dep.path);
        const ui = await readOxpDeclarativeUi(pkg);
        if (ui) {
          const parsed = pluginUiManifestSchema.safeParse({
            pluginId: dep.pluginId,
            pluginVersion: dep.pluginVersion,
            ...ui,
          });
          if (parsed.success) pluginUis.push(parsed.data);
        }
      } catch {
        // Declarative UI is optional presentation metadata; never block valid audio.
      }
    }
  }
  return {
    oxpPlugins,
    pluginUis,
    ...(config.plugins.policy ? { policy: config.plugins.policy } : {}),
    ...(config.plugins.loadBuiltins !== undefined ? { loadBuiltins: config.plugins.loadBuiltins } : {}),
    reads,
  };
}

/** Extract declarative UIs bundled inside explicit `withOxpRegistration` packages. */
export async function extractOxpDeclarativeUis(
  registrations: readonly RegisterOxpOptions[],
): Promise<PluginUiManifest[]> {
  const uis: PluginUiManifest[] = [];
  for (const reg of registrations) {
    try {
      const pkg = await openOxp(reg.path);
      if (!pkg.manifest.ui?.declarative) continue;
      const ui = await readOxpDeclarativeUi(pkg);
      if (!ui) continue;
      const parsed = pluginUiManifestSchema.safeParse({
        pluginId: pkg.manifest.plugin.pluginId,
        pluginVersion: pkg.manifest.plugin.pluginVersion,
        ...ui,
      });
      if (parsed.success) uis.push(parsed.data);
    } catch {
      // Ignore malformed optional UI metadata.
    }
  }
  return uis;
}

/** Return the concrete file path(s) to hash as read evidence for a solid `.oxp` or bundle `.oxp/`. */
export async function oxpReadEvidencePaths(oxpPath: string): Promise<string[]> {
  let info;
  try {
    info = await stat(oxpPath);
  } catch (cause) {
    if ((cause as NodeJS.ErrnoException).code === "ENOENT") {
      throw new OxitoneError(ErrorCode.AssetUnavailable, `OXP package not found: ${oxpPath}`, {
        cause,
        details: { path: oxpPath },
      });
    }
    throw cause;
  }
  if (!info.isDirectory()) return [oxpPath];
  const paths = new Set<string>([join(oxpPath, "oxp.json")]);
  try {
    const { manifest } = await readOxpManifestFast(oxpPath);
    try {
      const { artifact } = selectOxpTarget(manifest);
      paths.add(join(oxpPath, artifact.entry));
    } catch {
      // Unsupported host target still hashes oxp.json.
    }
    if (manifest.ui?.declarative) {
      paths.add(join(oxpPath, manifest.ui.declarative.entry));
    }
  } catch {
    // Malformed manifest is caught by validation after read capture.
  }
  return [...paths];
}

/** Merge manifest-declared and code-registered OXP packages without duplicate paths. */
export function mergeOxpPlugins(
  manifestOxp: readonly RegisterOxpOptions[],
  codeOxp: readonly RegisterOxpOptions[],
): RegisterOxpOptions[] {
  const seen = new Set<string>();
  const merged: RegisterOxpOptions[] = [];
  for (const item of [...manifestOxp, ...codeOxp]) {
    const key = canonicalPathSync(item.path);
    if (seen.has(key)) continue;
    seen.add(key);
    merged.push(item);
  }
  return merged;
}

/** Merge explicit code plugin UIs with OXP-bundled UIs (explicit UI wins per pluginId+version). */
export function mergePluginUis(codeUis: unknown, oxpUis: readonly PluginUiManifest[]): unknown[] {
  const existing = Array.isArray(codeUis) ? codeUis : [];
  const seen = new Set<string>();
  const merged: unknown[] = [];
  for (const ui of existing) {
    if (ui && typeof ui === "object" && "pluginId" in ui && "pluginVersion" in ui) {
      const key = `${String((ui as { pluginId: unknown }).pluginId)}@${String((ui as { pluginVersion: unknown }).pluginVersion)}`;
      seen.add(key);
    }
    merged.push(ui);
  }
  for (const ui of oxpUis) {
    const key = `${ui.pluginId}@${ui.pluginVersion}`;
    if (seen.has(key)) continue;
    seen.add(key);
    merged.push(ui);
  }
  return merged;
}
