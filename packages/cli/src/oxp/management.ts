import { resolve } from "node:path";
import {
  writeOxpRegistry,
  manageOxpUpdates,
  normalizeRegistrySource,
  readOxpRegistry,
  type OxpRegistrySource,
} from "@oxitone/oxp";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { readSettings, settingsPath, writeJson, type UpdateSettings } from "./settings.js";

export const managementHelp = [
  "  oxitone oxp registry <directory>",
  "  oxitone oxp configure [--registry <file|https-url> [--public-key <pem>]] [--mode off|check|apply]",
  "  oxitone oxp scan [--project <dir> | --global] [--registry <file|https-url> [--public-key <pem>]]",
  "  oxitone oxp update [pluginId] [--project <dir> | --global] [--check] [--registry <file|https-url> [--public-key <pem>]]",
];

async function configure(source?: OxpRegistrySource, mode?: UpdateSettings["mode"]) {
  const previous = await readSettings();
  if (!source && !mode) {
    console.log(JSON.stringify(previous ?? { mode: "off" }));
    return;
  }
  const input = source ?? previous;
  if (!input) throw new OxitoneError(ErrorCode.InvalidProject, "Provide --registry before setting an update mode");
  const settings: UpdateSettings = {
    formatVersion: 1,
    mode: mode ?? "check",
    ...normalizeRegistrySource(input),
  };
  if (settings.mode !== "off") await readOxpRegistry(settings);
  await writeJson(settingsPath(), settings);
  console.log(JSON.stringify(settings));
}

export async function runManagement(command: string, args: string[], usage: () => never) {
  if (command === "registry") {
    if (args.length !== 1 || !args[0] || args[0].startsWith("-")) usage();
    console.log(JSON.stringify(await writeOxpRegistry(resolve(args[0]))));
    return;
  }
  let projectRoot: string | undefined;
  let registry: string | undefined;
  let publicKey: string | undefined;
  let pluginId: string | undefined;
  let mode: UpdateSettings["mode"] | undefined;
  let global = false;
  let check = false;
  for (let i = 0; i < args.length; i++) {
    const flag = args[i]!;
    const value = () => {
      const next = args[++i];
      if (!next || next.startsWith("-")) return usage();
      return next;
    };
    if (flag === "--registry") registry = value();
    else if (flag === "--public-key") publicKey = value();
    else if (command === "configure") {
      if (flag !== "--mode") usage();
      const m = value();
      if (m !== "check" && m !== "apply" && m !== "off") usage();
      mode = m;
    } else if (flag === "--global") global = true;
    else if (flag === "--project") projectRoot = resolve(value());
    else if (command === "update" && flag === "--check") check = true;
    else if (command === "update" && !flag.startsWith("-") && !pluginId) pluginId = flag;
    else usage();
  }
  if ((global && projectRoot) || (publicKey && !registry)) usage();
  const override = registry ? { registry, ...(publicKey ? { publicKey } : {}) } : undefined;
  if (command === "configure") return configure(override, mode);
  const source = override ?? (await readSettings());
  const { registry: _registry, ...report } = await manageOxpUpdates({
    mode: command === "scan" ? "scan" : check ? "check" : "apply",
    ...(global ? {} : { projectRoot: projectRoot ?? process.cwd() }),
    ...(source ? { source } : {}),
    ...(pluginId ? { pluginId } : {}),
  });
  console.log(JSON.stringify(report, null, 2));
  if (command === "update" && report.issues.length)
    throw new OxitoneError(ErrorCode.PluginInstallFailed, "Some OXP packages need attention", {
      details: { issues: report.issues },
    });
}
