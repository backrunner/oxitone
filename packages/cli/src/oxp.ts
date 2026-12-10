import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import process from "node:process";
import {
  convertOxp,
  discoverAllOxpPlugins,
  discoverOxpPluginsInDir,
  generateProjectPluginsDts,
  inspectOxp,
  isValidTargetId,
  packOxp,
  packOxpFromConfig,
  resolveGlobalPluginDirs,
  type PackPresetInput,
  type PackResourceInput,
  type PackTargetInput,
} from "@oxitone/oxp";
import {
  ErrorCode,
  OxitoneError,
  oxpPluginSpecSchema,
  pluginManifestSchema,
  type OxpPackageFormat,
} from "@oxitone/protocol";
import { cmdInit } from "./oxp-init.js";
import { cmdInstall, readProjectConfig } from "./oxp-install.js";

function usage(): never {
  console.error(
    [
      "Usage:",
      "  oxitone oxp init <pluginId> [--dir <path>] [--lang rust|c] [--kind effect|instrument] [--name <name>] [--vendor <vendor>] [--license <spdx>]",
      "  oxitone oxp pack --config <oxp-pack.json> [-o <out.oxp>] [--format solid|bundle] [--compression deflate|store]",
      "  oxitone oxp pack --manifest <manifest.json> --target <target>=<binary> [-o <out.oxp>] [--format solid|bundle] [--compression deflate|store] [--ui <panel.json>] [--preset <id>:<name>=<file>] [--resource <entry>=<file>]",
      "  oxitone oxp convert <input.oxp> <output.oxp> --format solid|bundle [--compression deflate|store] [--align-4k|--no-align-4k]",
      "  oxitone oxp inspect <plugin.oxp>",
      "  oxitone oxp verify <plugin.oxp> [--sha256 <hex>]",
      "  oxitone oxp list [--project <dir>] [--global-only]",
      "  oxitone oxp install <plugin.oxp> [--global | --project <dir>] [--no-manifest]",
      "  oxitone oxp typegen [--project <dir>] [--out <file.d.ts>]",
    ].join("\n"),
  );
  process.exit(2);
}

async function cmdPack(args: string[]): Promise<void> {
  let configPath: string | undefined;
  let manifestPath: string | undefined;
  let outputPath: string | undefined;
  let format: OxpPackageFormat | undefined;
  let compression: "deflate" | "store" | undefined;
  let align4k: boolean | undefined;
  let displayName: string | undefined;
  let vendor: string | undefined;
  let category: string | undefined;
  let description: string | undefined;
  let license: string | undefined;
  let deterministic: "bitwise" | "bounded" | "non-deterministic" | undefined;
  let uiPath: string | undefined;
  let noTypes = false;
  const targets: PackTargetInput[] = [];
  const presets: PackPresetInput[] = [];
  const resources: PackResourceInput[] = [];

  for (let i = 0; i < args.length; i++) {
    const a = args[i]!;
    if (a === "--config") configPath = args[++i];
    else if (a === "--manifest") manifestPath = args[++i];
    else if (a === "-o" || a === "--out") outputPath = args[++i];
    else if (a === "--format") {
      const v = args[++i];
      if (v !== "solid" && v !== "bundle") usage();
      format = v;
    } else if (a === "--compression") {
      const v = args[++i];
      if (v !== "deflate" && v !== "store") usage();
      compression = v;
    } else if (a === "--no-align-4k") align4k = false;
    else if (a === "--align-4k") align4k = true;
    else if (a === "--name") displayName = args[++i];
    else if (a === "--vendor") vendor = args[++i];
    else if (a === "--category") category = args[++i];
    else if (a === "--description") description = args[++i];
    else if (a === "--license") license = args[++i];
    else if (a === "--deterministic") {
      const v = args[++i];
      if (v !== "bitwise" && v !== "bounded" && v !== "non-deterministic") usage();
      deterministic = v;
    } else if (a === "--ui") uiPath = args[++i];
    else if (a === "--no-types") noTypes = true;
    else if (a === "--target") {
      const spec = args[++i];
      const eq = spec?.indexOf("=") ?? -1;
      if (!spec || eq <= 0) usage();
      const target = spec.slice(0, eq);
      const filePath = resolve(spec.slice(eq + 1));
      if (!isValidTargetId(target)) {
        throw new OxitoneError(ErrorCode.PluginManifestMismatch, `unsupported target: ${target}`);
      }
      targets.push({ target, filePath });
    } else if (a === "--preset") {
      const spec = args[++i];
      const eq = spec?.indexOf("=") ?? -1;
      const colon = spec?.indexOf(":") ?? -1;
      if (!spec || eq <= 0 || colon <= 0 || colon > eq) usage();
      presets.push({
        id: spec.slice(0, colon),
        name: spec.slice(colon + 1, eq),
        filePath: resolve(spec.slice(eq + 1)),
      });
    } else if (a === "--resource") {
      const spec = args[++i];
      const eq = spec?.indexOf("=") ?? -1;
      if (!spec || eq <= 0) usage();
      resources.push({
        entry: spec.slice(0, eq),
        filePath: resolve(spec.slice(eq + 1)),
      });
    } else usage();
  }

  if (configPath) {
    const result = await packOxpFromConfig(resolve(configPath), {
      ...(outputPath ? { outputPath: resolve(outputPath) } : {}),
      ...(format ? { format } : {}),
      ...(compression ? { compression } : {}),
      ...(align4k !== undefined ? { align4k } : {}),
    });
    console.log(JSON.stringify(result, null, 2));
    return;
  }

  if (!manifestPath || targets.length === 0) usage();
  const raw = JSON.parse(await readFile(resolve(manifestPath), "utf8")) as Record<string, unknown>;
  const pluginManifest = pluginManifestSchema.parse(raw);
  const plugin = oxpPluginSpecSchema.parse({
    ...pluginManifest,
    displayName: displayName ?? (typeof raw.displayName === "string" ? raw.displayName : pluginManifest.pluginId),
    vendor: vendor ?? (typeof raw.vendor === "string" ? raw.vendor : "Oxitone"),
    ...(category ? { category } : typeof raw.category === "string" ? { category: raw.category } : {}),
    ...(description ? { description } : typeof raw.description === "string" ? { description: raw.description } : {}),
    ...(license ? { license } : typeof raw.license === "string" ? { license: raw.license } : {}),
  });
  const out = resolve(outputPath ?? `${plugin.pluginId}.oxp`);
  const result = await packOxp({
    outputPath: out,
    format: format ?? "solid",
    compression: compression ?? "deflate",
    ...(align4k !== undefined ? { align4k } : {}),
    plugin,
    targets,
    ...(uiPath ? { ui: { declarativePath: resolve(uiPath) } } : {}),
    ...(noTypes ? { types: false } : {}),
    ...(presets.length > 0 ? { presets } : {}),
    ...(resources.length > 0 ? { resources } : {}),
    ...(deterministic ? { deterministic } : {}),
  });
  console.log(JSON.stringify(result, null, 2));
}

async function cmdConvert(args: string[]): Promise<void> {
  const inputPath = args[0];
  const outputPath = args[1];
  if (!inputPath || inputPath.startsWith("-") || !outputPath || outputPath.startsWith("-")) usage();
  let format: OxpPackageFormat | undefined;
  let compression: "deflate" | "store" | undefined;
  let align4k: boolean | undefined;
  for (let i = 2; i < args.length; i++) {
    const a = args[i]!;
    if (a === "--format") {
      const v = args[++i];
      if (v !== "solid" && v !== "bundle") usage();
      format = v;
    } else if (a === "--compression") {
      const v = args[++i];
      if (v !== "deflate" && v !== "store") usage();
      compression = v;
    } else if (a === "--align-4k") align4k = true;
    else if (a === "--no-align-4k") align4k = false;
    else usage();
  }
  if (!format) usage();
  const result = await convertOxp(resolve(inputPath), resolve(outputPath), {
    format,
    ...(compression ? { compression } : {}),
    ...(align4k !== undefined ? { align4k } : {}),
  });
  console.log(JSON.stringify(result, null, 2));
}

async function cmdList(args: string[]): Promise<void> {
  let projectRoot = process.cwd();
  let globalOnly = false;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--project") projectRoot = resolve(args[++i] ?? usage());
    else if (args[i] === "--global-only") globalOnly = true;
    else usage();
  }
  const items = globalOnly
    ? (await Promise.all(resolveGlobalPluginDirs().map((d) => discoverOxpPluginsInDir(d, "global")))).flat()
    : await discoverAllOxpPlugins(projectRoot, await readProjectConfig(projectRoot));
  const summary = items.map((item) => ({
    pluginId: item.manifest.plugin.pluginId,
    pluginVersion: item.manifest.plugin.pluginVersion,
    displayName: item.manifest.plugin.displayName,
    vendor: item.manifest.plugin.vendor,
    kind: item.manifest.plugin.kind,
    origin: item.origin,
    format: item.format,
    targets: Object.keys(item.manifest.targets).sort(),
    path: item.path,
  }));
  console.log(JSON.stringify({ plugins: summary }, null, 2));
}

async function cmdInspectOrVerify(sub: "inspect" | "verify", args: string[]): Promise<void> {
  const target = args[0];
  if (!target || target.startsWith("-")) usage();
  let expectedSha256: string | undefined;
  for (let i = 1; i < args.length; i++) {
    if (sub === "verify" && args[i] === "--sha256") {
      expectedSha256 = args[++i];
      if (!expectedSha256) usage();
    } else {
      usage();
    }
  }
  const result = await inspectOxp(resolve(target));
  if (expectedSha256 && result.oxpSha256.toLowerCase() !== expectedSha256.toLowerCase()) {
    throw new OxitoneError(
      ErrorCode.PluginManifestMismatch,
      `OXP SHA-256 mismatch: expected ${expectedSha256}, actual ${result.oxpSha256}`,
    );
  }
  console.log(
    JSON.stringify(
      sub === "verify"
        ? {
            ok: true,
            pluginId: result.manifest.plugin.pluginId,
            pluginVersion: result.manifest.plugin.pluginVersion,
            format: result.format,
            oxpSha256: result.oxpSha256,
            targets: result.targets,
          }
        : result,
      null,
      2,
    ),
  );
}

async function cmdTypegen(args: string[]): Promise<void> {
  let projectRoot = process.cwd();
  let outOverride: string | undefined;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--project") projectRoot = resolve(args[++i] ?? usage());
    else if (args[i] === "--out" || args[i] === "-o") outOverride = resolve(args[++i] ?? usage());
    else usage();
  }
  const config = await readProjectConfig(projectRoot);
  const discovered = await discoverAllOxpPlugins(projectRoot, config);
  const uniqueIds = new Set(discovered.map((d) => d.manifest.plugin.pluginId));
  const dts = generateProjectPluginsDts(discovered.map((d) => d.manifest));
  const outFile = outOverride ?? join(projectRoot, ".oxitone", "plugins.d.ts");
  await mkdir(dirname(outFile), { recursive: true });
  await writeFile(outFile, dts, "utf8");
  console.log(JSON.stringify({ output: outFile, pluginCount: uniqueIds.size }, null, 2));
}

export async function runOxpCommand(args: string[]): Promise<void> {
  const [sub, ...rest] = args;
  if (!sub || sub === "--help" || sub === "-h") usage();
  if (sub === "init") return cmdInit(rest, usage);
  if (sub === "pack") return cmdPack(rest);
  if (sub === "convert") return cmdConvert(rest);
  if (sub === "inspect" || sub === "verify") return cmdInspectOrVerify(sub, rest);
  if (sub === "list") return cmdList(rest);
  if (sub === "install") return cmdInstall(rest, usage);
  if (sub === "typegen") return cmdTypegen(rest);
  usage();
}
