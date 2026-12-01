import { lstat, mkdir, readFile, realpath, rename, stat, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import {
  ErrorCode,
  OxitoneError,
  generatorInstallManifestSchema,
  type GeneratorCatalogEntry,
  type GeneratorManifestEntry,
  type McpServerRegistration,
} from "@oxitone/protocol";
import { captureSourceReads, type SourceRead } from "../files/read-set.js";
import { sourceHash } from "../syntax/program.js";

export interface DiscoveredGenerator {
  entry: GeneratorCatalogEntry;
  manifest?: GeneratorManifestEntry;
  entryPath?: string;
  cwd: string;
  reads: SourceRead[];
}

export function userGeneratorsPath(): string {
  const override = process.env.OXITONE_MCP_CONFIG?.trim();
  return resolve(override || join(homedir(), ".config", "oxitone", "mcp-generators.json"));
}

export function stableGeneratorHandle(
  scope: "user" | "package",
  sourceKey: string,
  entry: GeneratorManifestEntry,
): string {
  const raw = scope === "user" ? `user:${entry.generatorId}` : `pkg:${sourceKey}:${entry.generatorId}`;
  return raw.length <= 256 ? raw : sourceHash(`${raw}:${entry.version}`);
}

const contained = (root: string, path: string) => {
  const suffix = relative(root, path);
  return !isAbsolute(suffix) && suffix !== ".." && !suffix.startsWith("../");
};

export async function readStaticJson(path: string): Promise<{ value: unknown; reads: SourceRead[] }> {
  const info = await stat(path);
  if (!info.isFile() || info.size > 1024 * 1024) {
    throw new OxitoneError(ErrorCode.BudgetExceeded, "generator metadata exceeds 1 MiB");
  }
  const reads = await captureSourceReads([path]);
  const text = await readFile(path, "utf8");
  if (sourceHash(text) !== reads[0]!.sha256) {
    throw new OxitoneError(ErrorCode.SourceChanged, "generator metadata changed while reading");
  }
  return { value: JSON.parse(text), reads };
}

export async function resolveContainedGeneratorPath(root: string, path: string): Promise<string> {
  const candidate = resolve(root, path);
  if (isAbsolute(path) || !contained(root, candidate) || !contained(root, await realpath(candidate))) {
    throw new OxitoneError(ErrorCode.PluginManifestMismatch, "generator path escapes its package root");
  }
  return candidate;
}

export function toGeneratorCatalogEntry(
  scope: "user" | "package",
  sourceKey: string,
  manifest: GeneratorManifestEntry,
  status: GeneratorCatalogEntry["status"],
  diagnostic?: string,
): GeneratorCatalogEntry {
  return {
    handle: stableGeneratorHandle(scope, sourceKey, manifest),
    generatorId: manifest.generatorId,
    version: manifest.version,
    displayName: manifest.displayName,
    vendor: manifest.vendor,
    scope,
    transportKind: manifest.kind === "module" ? "module" : manifest.transport.kind,
    endpointLabel:
      manifest.kind === "module"
        ? manifest.entry
        : manifest.transport.kind === "http"
          ? manifest.transport.url
          : [manifest.transport.command, ...(manifest.transport.args ?? [])].join(" "),
    status,
    ...(diagnostic ? { diagnostic: diagnostic.slice(0, 2048) } : {}),
    actions: manifest.actions ?? [],
  };
}

export async function discoverUserGenerators(
  root: string,
): Promise<{ generators: DiscoveredGenerator[]; reads: SourceRead[] }> {
  const configPath = userGeneratorsPath();
  let parsed: { value: unknown; reads: SourceRead[] };
  let manifest: ReturnType<typeof generatorInstallManifestSchema.parse>;
  try {
    parsed = await readStaticJson(configPath);
    manifest = generatorInstallManifestSchema.parse(parsed.value);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return { generators: [], reads: [] };
    return {
      reads: [],
      generators: [
        {
          cwd: root,
          reads: [],
          entry: {
            handle: sourceHash(`user-invalid:${configPath}`),
            generatorId: "user.config",
            version: "0.0.0",
            displayName: "User MCP Config",
            vendor: "Local",
            scope: "user",
            transportKind: "http",
            endpointLabel: configPath,
            status: "invalid",
            diagnostic: String(error).slice(0, 2048),
            actions: [],
          },
        },
      ],
    };
  }
  const generators: DiscoveredGenerator[] = [];
  for (const item of manifest.generators) {
    if (item.kind === "module") {
      try {
        const userRoot = await realpath(dirname(configPath));
        const entryPath = await resolveContainedGeneratorPath(userRoot, item.entry);
        if (!(await lstat(entryPath)).isFile()) throw new Error("generator module entry is missing");
        generators.push({
          manifest: item,
          entryPath,
          cwd: userRoot,
          reads: parsed.reads,
          entry: toGeneratorCatalogEntry("user", "local", item, "ready"),
        });
      } catch (error) {
        generators.push({
          manifest: item,
          cwd: dirname(configPath),
          reads: parsed.reads,
          entry: toGeneratorCatalogEntry("user", "local", item, "invalid", String(error)),
        });
      }
    } else {
      const status = item.actions && item.actions.length > 0 ? "ready" : "uninspected";
      generators.push({
        manifest: item,
        cwd: root,
        reads: parsed.reads,
        entry: toGeneratorCatalogEntry("user", "local", item, status),
      });
    }
  }
  return { generators, reads: parsed.reads };
}

async function readUserManifest(): Promise<{ path: string; generators: GeneratorManifestEntry[] }> {
  const path = userGeneratorsPath();
  try {
    const raw = await readFile(path, "utf8");
    const parsed = generatorInstallManifestSchema.parse(JSON.parse(raw));
    return { path, generators: [...parsed.generators] };
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return { path, generators: [] };
    throw error;
  }
}

async function writeUserManifest(path: string, generators: GeneratorManifestEntry[]): Promise<void> {
  const manifest = generatorInstallManifestSchema.parse({ formatVersion: 1, generators });
  await mkdir(dirname(path), { recursive: true });
  const temp = join(dirname(path), `.mcp-generators-${process.pid}-${Date.now()}.tmp`);
  await writeFile(temp, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  await rename(temp, path);
}

export async function addUserMcpServer(server: McpServerRegistration): Promise<void> {
  const { path, generators } = await readUserManifest();
  const next: GeneratorManifestEntry = {
    kind: "mcp",
    generatorId: server.generatorId,
    version: server.version ?? "1.0.0",
    displayName: server.displayName,
    vendor: server.vendor ?? "Custom MCP",
    transport: server.transport,
    ...(server.polling ? { polling: server.polling } : {}),
    ...(server.actions && server.actions.length > 0 ? { actions: server.actions } : {}),
  };
  const filtered = generators.filter((entry) => entry.generatorId !== next.generatorId);
  filtered.push(next);
  await writeUserManifest(path, filtered);
}

export async function removeUserMcpServer(handleOrId: string): Promise<boolean> {
  const { path, generators } = await readUserManifest();
  const filtered = generators.filter(
    (entry) => entry.generatorId !== handleOrId && stableGeneratorHandle("user", "local", entry) !== handleOrId,
  );
  if (filtered.length === generators.length) return false;
  await writeUserManifest(path, filtered);
  return true;
}
