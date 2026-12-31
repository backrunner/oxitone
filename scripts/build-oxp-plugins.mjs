#!/usr/bin/env node
/**
 * Build & pack standalone `.oxp` plugins (built-ins, Bitwave and fixtures)
 * into a single directory with an `index.json` build cache and a `registry.json` for solid releases.
 */
import { execFile as execFileCb } from "node:child_process";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";
import {
  writeOxpRegistry,
  currentTargetId,
  defaultBinaryFilename,
  inspectOxp,
  packOxp,
} from "../packages/oxp/dist/index.js";
import { cargoDylibPath, packExampleDrums, packFixtureGain } from "./oxp-builtin-fixtures.mjs";
import { BITWAVE_ID, packBitwave } from "./oxp/bitwave.mjs";
import { PATINA_ID, packPatina } from "./oxp/patina.mjs";

const execFile = promisify(execFileCb);
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

async function newestMtimeMs(paths) {
  let latest = 0;
  async function walk(p) {
    let info;
    try {
      info = await stat(p);
    } catch {
      return;
    }
    if (info.isFile()) {
      if (info.mtimeMs > latest) latest = info.mtimeMs;
    } else if (info.isDirectory()) {
      for (const name of await readdir(p)) await walk(join(p, name));
    }
  }
  for (const p of paths) await walk(join(REPO_ROOT, p));
  return Math.floor(latest);
}

async function loadBuiltinMeta(profile) {
  const args = [
    "run",
    "--locked",
    ...(profile === "release" ? ["--release"] : []),
    "--bin",
    "oxp-builtin-meta",
    "-p",
    "oxitone-oxp-builtin",
  ];
  const { stdout } = await execFile("cargo", args, { cwd: REPO_ROOT, maxBuffer: 16 * 1024 * 1024 });
  return JSON.parse(stdout);
}

async function readExistingIndex(indexPath) {
  try {
    return JSON.parse(await readFile(indexPath, "utf8"));
  } catch {
    return undefined;
  }
}

async function pathExists(p) {
  try {
    await stat(p);
    return true;
  } catch {
    return false;
  }
}

export async function buildOxpPlugins(opts = {}) {
  const outDir = resolve(opts.outDir ?? join(REPO_ROOT, "target", "oxp-plugins"));
  const format = opts.format ?? "solid";
  const compression = opts.compression ?? "deflate";
  const align4k = opts.align4k ?? true;
  const profile = opts.profile ?? "release";
  const force = opts.force ?? false;
  const quiet = opts.quiet ?? false;
  const target = currentTargetId();
  await mkdir(outDir, { recursive: true });
  const log = (msg) => {
    if (!quiet) console.error(msg);
  };

  const sourceMtimeMs = await newestMtimeMs([
    "include/oxitone_plugin.h",
    "crates/core/src",
    "crates/dsp/src",
    "crates/plugin/src",
    "crates/graph/src",
    "crates/samples/src",
    "crates/instruments/src",
    "crates/mixer/src",
    "crates/oxp-builtin/src",
    "crates/oxp-builtin/build.rs",
    "registry/official.json",
    "crates/bitwave/src",
    "crates/bitwave/Cargo.toml",
    "scripts/oxp",
    "scripts/oxp-builtin-fixtures.mjs",
    "examples/panels",
    "crates/patina/src",
    "crates/patina/Cargo.toml",
    "crates/example-drums/src",
    "crates/example-drums/manifest.json",
    "crates/render/tests/fixtures/gain.c",
    "crates/render/tests/fixtures/gain.json",
  ]);

  const indexPath = join(outDir, "index.json");
  const prevIndex = await readExistingIndex(indexPath);
  const canReuseCache =
    !force &&
    prevIndex &&
    prevIndex.format === format &&
    prevIndex.compression === compression &&
    prevIndex.align4k === align4k &&
    prevIndex.profile === profile &&
    prevIndex.target === target &&
    typeof prevIndex.sourceMtimeMs === "number" &&
    prevIndex.sourceMtimeMs >= sourceMtimeMs &&
    prevIndex.plugins &&
    typeof prevIndex.plugins === "object";

  let requestedIds = opts.plugins ? [...new Set(opts.plugins)] : undefined;
  let builtinMeta;
  if (!requestedIds || requestedIds.some((id) => id.startsWith("oxitone.") && id !== BITWAVE_ID && id !== PATINA_ID)) {
    builtinMeta = await loadBuiltinMeta(profile);
  }
  const builtinById = new Map((builtinMeta ?? []).map((entry) => [entry.pluginId, entry]));
  if (!requestedIds) requestedIds = [...builtinById.keys(), BITWAVE_ID, PATINA_ID, "example.drums", "fixture.gain"];

  const results = {};
  const mergedPlugins = canReuseCache ? { ...prevIndex.plugins } : {};
  let builtCount = 0;
  let cachedCount = 0;
  const packCtx = { format, compression, align4k, profile, target };

  for (const id of requestedIds) {
    const outPath = join(outDir, `${id}.oxp`);
    const cached = canReuseCache ? prevIndex.plugins[id] : undefined;
    if (cached && cached.path === outPath && (await pathExists(outPath))) {
      results[id] = cached;
      cachedCount++;
      continue;
    }
    log(`[oxp] building ${id} (${profile}, ${format})...`);
    if (id === BITWAVE_ID) {
      await packBitwave(REPO_ROOT, outPath, packCtx);
    } else if (id === PATINA_ID) {
      await packPatina(REPO_ROOT, outPath, packCtx);
    } else if (id === "example.drums") {
      await packExampleDrums(REPO_ROOT, outPath, packCtx);
    } else if (id === "fixture.gain") {
      await packFixtureGain(REPO_ROOT, outPath, packCtx);
    } else if (builtinById.has(id)) {
      const meta = builtinById.get(id);
      await execFile(
        "cargo",
        ["build", "--locked", ...(profile === "release" ? ["--release"] : []), "--lib", "-p", "oxitone-oxp-builtin"],
        { cwd: REPO_ROOT, env: { ...process.env, OXITONE_OXP_PLUGIN_ID: id } },
      );
      await packOxp({
        outputPath: outPath,
        format,
        compression,
        align4k,
        plugin: {
          ...meta.manifest,
          displayName: meta.displayName,
          vendor: "Oxitone",
          category: meta.category,
          license: "MPL-2.0",
        },
        targets: [
          {
            target,
            filePath: cargoDylibPath(REPO_ROOT, profile, "oxitone_oxp_builtin"),
            filename: defaultBinaryFilename(id, target),
          },
        ],
      });
    } else {
      throw new Error(`Unknown plugin ID for build-oxp-plugins: ${id}`);
    }

    const verified = await inspectOxp(outPath);
    const record = {
      pluginId: verified.manifest.plugin.pluginId,
      pluginVersion: verified.manifest.plugin.pluginVersion,
      displayName: verified.manifest.plugin.displayName,
      path: outPath,
      format: verified.format,
      target,
      oxpSha256: verified.oxpSha256,
      binarySha256: verified.manifest.targets[target].sha256,
    };
    results[id] = record;
    mergedPlugins[id] = record;
    builtCount++;
  }

  const indexData = {
    format,
    compression,
    align4k,
    profile,
    target,
    sourceMtimeMs,
    plugins: Object.fromEntries(Object.entries(mergedPlugins).sort(([a], [b]) => a.localeCompare(b))),
  };
  await writeFile(indexPath, `${JSON.stringify(indexData, null, 2)}\n`, "utf8");
  const registryPath = join(outDir, "registry.json");
  if (format === "solid") {
    await writeOxpRegistry(outDir, new Set(Object.keys(mergedPlugins).map((id) => `${id}.oxp`)));
  }
  return {
    outDir,
    indexPath,
    ...(format === "solid" ? { registryPath } : {}),
    format,
    target,
    profile,
    builtCount,
    cachedCount,
    totalCount: requestedIds.length,
    plugins: results,
  };
}

function parseCliArgs(argv) {
  const opts = {};
  const plugins = [];
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--all") continue;
    else if (a === "--plugins") {
      const list = argv[++i];
      if (!list) throw new Error("--plugins requires a comma-separated list");
      for (const id of list
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean))
        plugins.push(id);
    } else if (a === "--out" || a === "-o") opts.outDir = argv[++i];
    else if (a === "--format") opts.format = argv[++i];
    else if (a === "--compression") opts.compression = argv[++i];
    else if (a === "--align-4k") opts.align4k = true;
    else if (a === "--no-align-4k") opts.align4k = false;
    else if (a === "--profile") opts.profile = argv[++i];
    else if (a === "--force") opts.force = true;
    else if (a === "--json") opts.quiet = true;
    else if (a === "--help" || a === "-h") {
      console.log(
        "Usage: node scripts/build-oxp-plugins.mjs [--all | --plugins id1,id2] [--out dir] [--format solid|bundle] [--compression deflate|store] [--align-4k|--no-align-4k] [--profile release|debug] [--force] [--json]",
      );
      process.exit(0);
    } else {
      throw new Error(`Unknown flag: ${a}`);
    }
  }
  if (plugins.length > 0) opts.plugins = plugins;
  return opts;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const summary = await buildOxpPlugins(parseCliArgs(process.argv.slice(2)));
  const { plugins: _plugins, ...brief } = summary;
  console.log(JSON.stringify(brief, null, 2));
}
