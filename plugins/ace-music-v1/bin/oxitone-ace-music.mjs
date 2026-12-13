#!/usr/bin/env node
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import {
  buildOxitoneAceMusicCrate,
  checkDaemonHealth,
  ensureDaemonRunning,
  ensureNativeBinaryBuilt,
  resolveAceMusicSubmoduleDir,
  resolveDaemonUrl,
  resolveModelCacheDir,
  resolveNativeAceMusicBinary,
  resolvePluginCacheDir,
} from "../src/daemon-client.mjs";
import { installDawGenerator, resolveUserGeneratorsPath, uninstallDawGenerator } from "../src/installer.mjs";
import { DEFAULT_DAEMON_HOST, DEFAULT_DAEMON_PORT } from "../src/manifest.mjs";
import { runMcpStdioProxy } from "../src/mcp-stdio-proxy.mjs";

const PLUGIN_ROOT = fileURLToPath(new URL("../", import.meta.url));

function parseFlag(args, flag) {
  const idx = args.indexOf(flag);
  return idx >= 0 && idx + 1 < args.length ? args[idx + 1] : undefined;
}

function runNativeSubcommand(subcmd, extraArgs = []) {
  const nativeBin = ensureNativeBinaryBuilt();
  return new Promise((resolveCode, rejectErr) => {
    const child = spawn(nativeBin, [subcmd, ...extraArgs], {
      stdio: "inherit",
      env: process.env,
    });
    child.on("error", rejectErr);
    child.on("close", (code) => resolveCode(code ?? 1));
  });
}

async function main() {
  const [, , subcommand = "help", ...rest] = process.argv;

  if (subcommand === "mcp-stdio") {
    const daemonUrl = parseFlag(rest, "--daemon-url");
    await runMcpStdioProxy({ daemonUrl });
    return;
  }

  if (subcommand === "install") {
    const configPath = parseFlag(rest, "--config");
    const daemonUrl = parseFlag(rest, "--daemon-url");
    const res = await installDawGenerator({ configPath, daemonUrl });
    console.log(`Registered ${res.generatorId} in Oxitone DAW config: ${res.configPath}`);
    return;
  }

  if (subcommand === "uninstall") {
    const configPath = parseFlag(rest, "--config");
    const res = await uninstallDawGenerator({ configPath });
    console.log(
      res.removed ? `Removed plugin from ${res.configPath}` : `Plugin was not registered in ${res.configPath}`,
    );
    return;
  }

  if (subcommand === "build-native") {
    const bin = buildOxitoneAceMusicCrate();
    console.log(`Built oxitone-acemusic-mlx binary: ${bin}`);
    return;
  }

  if (subcommand === "setup") {
    const hasModelsFlag = rest.includes("--models-dir");
    const args = hasModelsFlag ? rest : ["--models-dir", resolveModelCacheDir(), ...rest];
    const code = await runNativeSubcommand("setup", args);
    process.exit(code);
  }

  if (subcommand === "daemon") {
    if (rest.includes("--ensure")) {
      const ensured = await ensureDaemonRunning({ daemonUrl: parseFlag(rest, "--daemon-url") });
      console.log(`Daemon ready at ${ensured.baseUrl} (spawned=${ensured.spawned})`);
      return;
    }
    const host = parseFlag(rest, "--host") ?? DEFAULT_DAEMON_HOST;
    const port = parseFlag(rest, "--port") ?? String(DEFAULT_DAEMON_PORT);
    const hasModelsFlag = rest.includes("--models-dir");
    const extra = rest.filter(
      (_, i, arr) => arr[i] !== "--host" && arr[i - 1] !== "--host" && arr[i] !== "--port" && arr[i - 1] !== "--port",
    );
    const args = [
      "--host",
      host,
      "--port",
      port,
      ...(hasModelsFlag ? [] : ["--models-dir", resolveModelCacheDir()]),
      ...extra,
    ];
    const code = await runNativeSubcommand("daemon", args);
    process.exit(code);
  }

  if (subcommand === "benchmark" || subcommand === "generate" || subcommand === "split-stems") {
    const hasModelsFlag = rest.includes("--models-dir");
    const args = hasModelsFlag ? rest : ["--models-dir", resolveModelCacheDir(), ...rest];
    const code = await runNativeSubcommand(subcommand, args);
    process.exit(code);
  }

  if (subcommand === "doctor") {
    const daemonUrl = resolveDaemonUrl(parseFlag(rest, "--daemon-url"));
    const health = await checkDaemonHealth(daemonUrl);
    console.log(
      JSON.stringify(
        {
          pluginRoot: PLUGIN_ROOT,
          engine: "pure-rust-metal-and-cpp20-libmlx",
          pythonDependency: false,
          dawConfigPath: resolveUserGeneratorsPath(),
          pluginCacheDir: resolvePluginCacheDir(),
          modelCacheDir: resolveModelCacheDir(),
          submoduleDir: resolveAceMusicSubmoduleDir(),
          workspaceCratePackage: "oxitone-acemusic-mlx",
          nativeEngineBinary: resolveNativeAceMusicBinary(),
          daemonUrl,
          daemonRunning: Boolean(health?.ok),
          daemonHealth: health,
        },
        null,
        2,
      ),
    );
    return;
  }

  console.log(`Usage: oxitone-ace-music <command>
Commands:
  install       Register ACE Music V1 (Local MLX) into Oxitone DAW (~/.config/oxitone/mcp-generators.json)
  uninstall     Remove ACE Music V1 from Oxitone DAW user generators config
  build-native  Compile the native Rust + Metal/C++20 oxitone-acemusic-mlx binary
  setup         Download weights & convert BS-RoFormer .ckpt -> FP16 safetensors in pure Rust
  daemon        Run the resident native Apple Silicon generation & 12/16-stem separation daemon
  mcp-stdio     Run the lightweight MCP JSON-RPC 2.0 stdio proxy for Oxitone DAW
  generate      Generate a 48 kHz mastered stereo WAV directly via the native engine
  split-stems   Demix an audio file into 2/4/12/16 phase-conserving stems in pure Rust + Metal
  benchmark     Run Apple Silicon Metal kernel & end-to-end generation + 12/16-stem Null-Test benchmarks
  doctor        Inspect plugin paths, native binary, and resident daemon health`);
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
});
