import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
  GENERATOR_ACTIONS,
  PLUGIN_DISPLAY_NAME,
  PLUGIN_ID,
  PLUGIN_VENDOR,
  PLUGIN_VERSION,
  POLLING_SPEC,
} from "./manifest.mjs";

const PLUGIN_ROOT = fileURLToPath(new URL("../", import.meta.url));
const CLI_ENTRY = join(PLUGIN_ROOT, "bin", "oxitone-ace-music.mjs");

export function resolveUserGeneratorsPath(overridePath) {
  const custom = overridePath ?? process.env.OXITONE_MCP_CONFIG?.trim();
  return resolve(custom || join(homedir(), ".config", "oxitone", "mcp-generators.json"));
}

export function buildUserGeneratorEntry(options = {}) {
  const nodePath = options.nodePath ?? process.execPath;
  const cliEntry = options.cliEntry ?? CLI_ENTRY;
  const extraArgs = options.daemonUrl ? ["--daemon-url", options.daemonUrl] : [];
  return {
    kind: "mcp",
    generatorId: PLUGIN_ID,
    version: PLUGIN_VERSION,
    displayName: PLUGIN_DISPLAY_NAME,
    vendor: PLUGIN_VENDOR,
    license: "MPL-2.0",
    transport: {
      kind: "stdio",
      command: nodePath,
      args: [cliEntry, "mcp-stdio", ...extraArgs],
    },
    polling: POLLING_SPEC,
    actions: GENERATOR_ACTIONS,
  };
}

async function readManifest(configPath) {
  try {
    const text = await readFile(configPath, "utf8");
    const parsed = JSON.parse(text);
    if (!parsed || typeof parsed !== "object" || parsed.formatVersion !== 1 || !Array.isArray(parsed.generators)) {
      throw new Error(`Unsupported Oxitone user generator manifest at ${configPath}`);
    }
    return [...parsed.generators];
  } catch (error) {
    if (error && error.code === "ENOENT") return [];
    throw error;
  }
}

async function writeManifestAtomically(configPath, generators) {
  await mkdir(dirname(configPath), { recursive: true });
  const tempPath = join(dirname(configPath), `.mcp-generators-${process.pid}-${Date.now()}.tmp`);
  const payload = JSON.stringify({ formatVersion: 1, generators }, null, 2);
  await writeFile(tempPath, `${payload}\n`, "utf8");
  await rename(tempPath, configPath);
}

export async function installDawGenerator(options = {}) {
  const configPath = resolveUserGeneratorsPath(options.configPath);
  const existing = await readManifest(configPath);
  const entry = buildUserGeneratorEntry(options);
  const next = existing.filter((item) => item?.generatorId !== PLUGIN_ID);
  next.push(entry);
  await writeManifestAtomically(configPath, next);
  return { configPath, generatorId: PLUGIN_ID };
}

export async function uninstallDawGenerator(options = {}) {
  const configPath = resolveUserGeneratorsPath(options.configPath);
  const existing = await readManifest(configPath);
  const next = existing.filter((item) => item?.generatorId !== PLUGIN_ID);
  const removed = next.length !== existing.length;
  if (removed) {
    await writeManifestAtomically(configPath, next);
  }
  return { configPath, removed };
}
