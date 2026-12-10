import { readFile, stat } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import {
  ErrorCode,
  SOURCE_PROJECT_FORMAT_VERSION,
  oxpPackConfigSchema,
  oxpPluginSpecSchema,
  pluginManifestSchema,
  pluginUiManifestSchema,
  sourceProjectConfigSchema,
  type EngineOptions,
  type OxpPackConfig,
  type OxpPackageFormat,
  type PluginUiManifest,
  type RegisterOxpOptions,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import { oxpError } from "./format.js";
import {
  packOxp,
  type PackOxpResult,
  type PackPresetInput,
  type PackResourceInput,
  type PackTargetInput,
} from "./pack.js";
import { openOxp, readOxpDeclarativeUi } from "./package.js";
import { resolveProjectOxpDependencies, type ResolvedOxpDependency } from "./resolver.js";

export { oxpPackConfigSchema, type OxpPackConfig };

export interface ResolvedProjectOxp {
  projectRoot: string;
  config?: SourceProjectConfig;
  policy?: NonNullable<EngineOptions["allowPlugins"]>;
  loadBuiltins?: boolean;
  dependencies: ResolvedOxpDependency[];
  registerOptions: RegisterOxpOptions[];
  pluginUis: PluginUiManifest[];
}

/** Read and validate `<projectRoot>/oxitone.json`, returning `undefined` when absent. */
export async function loadProjectOxpManifest(projectRoot: string): Promise<SourceProjectConfig | undefined> {
  const manifestPath = join(resolve(projectRoot), "oxitone.json");
  let text: string;
  try {
    const info = await stat(manifestPath);
    if (!info.isFile()) return undefined;
    text = await readFile(manifestPath, "utf8");
  } catch (err) {
    if ((err as NodeJS.ErrnoException)?.code === "ENOENT") return undefined;
    throw err;
  }
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (err) {
    throw oxpError(
      `invalid JSON in ${manifestPath}: ${err instanceof Error ? err.message : String(err)}`,
      ErrorCode.InvalidProject,
    );
  }
  if (
    typeof raw === "object" &&
    raw !== null &&
    "formatVersion" in raw &&
    (raw as { formatVersion?: unknown }).formatVersion !== SOURCE_PROJECT_FORMAT_VERSION
  ) {
    throw oxpError(
      `unsupported oxitone.json formatVersion: ${String((raw as { formatVersion?: unknown }).formatVersion)}`,
      ErrorCode.ProtocolVersionUnsupported,
    );
  }
  const parsed = sourceProjectConfigSchema.safeParse(raw);
  if (!parsed.success) {
    const issue = parsed.error.issues[0];
    throw oxpError(
      `invalid oxitone.json${issue ? ` at ${issue.path.join(".") || "root"}: ${issue.message}` : ""}`,
      ErrorCode.InvalidProject,
    );
  }
  return parsed.data;
}

/**
 * One-call project OXP resolver for standalone scripts and hosts:
 * reads `oxitone.json`, resolves all declared `plugins.dependencies`, and extracts
 * any bundled declarative UIs.
 */
export async function resolveProjectOxp(
  projectRoot: string,
  configOverride?: SourceProjectConfig,
): Promise<ResolvedProjectOxp> {
  const absRoot = resolve(projectRoot);
  const config = configOverride ?? (await loadProjectOxpManifest(absRoot));
  if (!config?.plugins) {
    return {
      projectRoot: absRoot,
      ...(config ? { config } : {}),
      dependencies: [],
      registerOptions: [],
      pluginUis: [],
    };
  }
  const dependencies = await resolveProjectOxpDependencies(absRoot, config);
  const registerOptions = dependencies.map((dep) => dep.registerOptions);
  const pluginUis: PluginUiManifest[] = [];
  for (const dep of dependencies) {
    if (!dep.manifest.ui?.declarative) continue;
    try {
      const pkg = await openOxp(dep.path);
      const ui = await readOxpDeclarativeUi(pkg);
      if (!ui) continue;
      const parsed = pluginUiManifestSchema.safeParse({
        pluginId: dep.pluginId,
        pluginVersion: dep.pluginVersion,
        ...ui,
      });
      if (parsed.success) pluginUis.push(parsed.data);
    } catch {
      // Declarative UI is optional presentation metadata; never block valid audio.
    }
  }
  return {
    projectRoot: absRoot,
    config,
    ...(config.plugins.policy ? { policy: config.plugins.policy } : {}),
    ...(config.plugins.loadBuiltins !== undefined ? { loadBuiltins: config.plugins.loadBuiltins } : {}),
    dependencies,
    registerOptions,
    pluginUis,
  };
}

export interface PackFromConfigOverrides {
  outputPath?: string;
  format?: OxpPackageFormat;
  compression?: "deflate" | "store";
  align4k?: boolean;
}

/** Pack a plugin `.oxp` artifact directly from a declarative `oxp-pack.json` file. */
export async function packOxpFromConfig(
  configPath: string,
  overrides: PackFromConfigOverrides = {},
): Promise<PackOxpResult> {
  const absConfig = resolve(configPath);
  const baseDir = dirname(absConfig);
  const rawConfig = JSON.parse(await readFile(absConfig, "utf8")) as unknown;
  const cfg = oxpPackConfigSchema.parse(rawConfig);
  const rawManifest = JSON.parse(await readFile(resolve(baseDir, cfg.manifest), "utf8")) as Record<string, unknown>;
  const baseManifest = pluginManifestSchema.parse(rawManifest);
  const plugin = oxpPluginSpecSchema.parse({
    ...baseManifest,
    displayName:
      cfg.displayName ??
      (typeof rawManifest.displayName === "string" ? rawManifest.displayName : baseManifest.pluginId),
    vendor: cfg.vendor ?? (typeof rawManifest.vendor === "string" ? rawManifest.vendor : "Oxitone"),
    ...(cfg.category
      ? { category: cfg.category }
      : typeof rawManifest.category === "string"
        ? { category: rawManifest.category }
        : {}),
    ...(cfg.description
      ? { description: cfg.description }
      : typeof rawManifest.description === "string"
        ? { description: rawManifest.description }
        : {}),
    ...(cfg.license
      ? { license: cfg.license }
      : typeof rawManifest.license === "string"
        ? { license: rawManifest.license }
        : {}),
  });
  const targets: PackTargetInput[] = Object.entries(cfg.targets)
    .filter((entry): entry is [string, string] => typeof entry[1] === "string")
    .map(([target, relPath]) => ({
      target: target as PackTargetInput["target"],
      filePath: resolve(baseDir, relPath),
    }));
  const presets: PackPresetInput[] | undefined = cfg.presets?.map((p) => ({
    id: p.id,
    name: p.name,
    filePath: resolve(baseDir, p.path),
  }));
  const resources: PackResourceInput[] | undefined = cfg.resources
    ? Object.entries(cfg.resources).map(([entry, relPath]) => ({
        entry,
        filePath: resolve(baseDir, relPath),
      }))
    : undefined;
  const typesOption =
    cfg.types === false
      ? false
      : typeof cfg.types === "string"
        ? await readFile(resolve(baseDir, cfg.types), "utf8")
        : undefined;
  const outputPath = resolve(
    overrides.outputPath ?? (cfg.out ? resolve(baseDir, cfg.out) : resolve(baseDir, `${plugin.pluginId}.oxp`)),
  );
  const align4k = overrides.align4k ?? cfg.align4k;
  return packOxp({
    outputPath,
    format: overrides.format ?? cfg.format ?? "solid",
    compression: overrides.compression ?? cfg.compression ?? "deflate",
    ...(align4k !== undefined ? { align4k } : {}),
    plugin,
    targets,
    ...(cfg.ui ? { ui: { declarativePath: resolve(baseDir, cfg.ui) } } : {}),
    ...(typesOption !== undefined ? { types: typesOption } : {}),
    ...(presets && presets.length > 0 ? { presets } : {}),
    ...(resources && resources.length > 0 ? { resources } : {}),
    ...(cfg.deterministic ? { deterministic: cfg.deterministic } : {}),
  });
}
