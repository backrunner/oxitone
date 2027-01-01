import { resolve } from "node:path";
import {
  createOxpUpdateSession,
  normalizeRegistrySource,
  writeOxpRegistry,
  writePrivateOxpRegistry,
  type OxpManagementReport,
} from "@oxitone/oxp";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { configure } from "./configure.js";
import { readSettings } from "./settings.js";
import { profiles, findSource, includesPlugin, invalid, type RegistryProfile } from "./sources.js";

export const managementHelp = [
  "  oxitone oxp registry <directory> [--product-id <sku> --out <assets-dir> --signing-key-env <name>]",
  "  oxitone oxp configure [--registry <file|https-url> [--public-key <pem>]] [--mode off|check|apply] [--allow-verified <@scope/oxp-name> | --remove-verified <name>]",
  "  oxitone oxp configure --source <name> [--registry <https-url> --public-key <pem> --plugins <id,...> [--product-id <sku>] [--token-env <name>] [--license-id-env <name>]] [--mode off|check|apply]",
  "  oxitone oxp configure --remove-source <name>",
  "  oxitone oxp install <pluginId>@<version> --source <name> [--global | --project <dir>] [--no-manifest]",
  "  oxitone oxp scan [--project <dir> | --global] [--source <name> | --registry <file|https-url> [--public-key <pem>]]",
  "  oxitone oxp update [pluginId] [--project <dir> | --global] [--check] [--source <name> | --registry <file|https-url> [--public-key <pem>]]",
];

async function buildIndex(args: string[], usage: () => never) {
  const dir = args[0];
  if (!dir || dir.startsWith("-")) usage();
  if (args.length === 1) return console.log(JSON.stringify(await writeOxpRegistry(resolve(dir))));
  const flags = new Map<string, string>();
  for (let i = 1; i < args.length; i += 2) {
    const key = args[i]!,
      value = args[i + 1];
    if (
      !["--product-id", "--out", "--signing-key-env"].includes(key) ||
      !value ||
      value.startsWith("-") ||
      flags.has(key)
    )
      usage();
    flags.set(key, value);
  }
  if (flags.size !== 3) usage();
  const envName = flags.get("--signing-key-env")!;
  if (!/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(envName)) invalid("Expected a signing key environment variable name");
  const signingKey = process.env[envName];
  if (!signingKey) invalid("Missing registry signing key");
  const result = await writePrivateOxpRegistry(dir, {
    outputDirectory: flags.get("--out")!,
    signingKey,
    access: { productId: flags.get("--product-id")!, tokenRequired: true, licenseIdRequired: true },
  });
  console.log(JSON.stringify(result));
}

async function routes(name?: string, registry?: string, publicKey?: string, pluginId?: string) {
  const sources = profiles(await readSettings());
  const reserved = sources.flatMap((s) => s.plugins ?? []);
  const list: (RegistryProfile | undefined)[] = name
    ? [findSource(sources, name)]
    : registry
      ? [
          {
            name: "default",
            mode: "check",
            excluded: reserved,
            ...normalizeRegistrySource({ registry, ...(publicKey ? { publicKey } : {}) }),
          },
        ]
      : sources;
  if (!name && !registry && !sources.some((s) => s.name === "default")) list.push(undefined);
  return list
    .map((source) => ({
      source,
      select: (id: string) => (source ? includesPlugin(source, id) : !reserved.includes(id)),
    }))
    .filter((route) => !pluginId || route.select(pluginId));
}

export async function runManagement(command: string, args: string[], usage: () => never) {
  if (command === "registry") return buildIndex(args, usage);
  if (command === "configure") return configure(args, usage);
  let projectRoot: string | undefined;
  let registry: string | undefined;
  let publicKey: string | undefined;
  let name: string | undefined;
  let pluginId: string | undefined;
  let global = false;
  let check = false;
  for (let i = 0; i < args.length; i++) {
    const flag = args[i]!;
    const value = () => {
      const next = args[++i];
      if (!next || next.startsWith("-")) return usage();
      return next;
    };
    if (flag === "--registry" && !registry) registry = value();
    else if (flag === "--public-key" && !publicKey) publicKey = value();
    else if (flag === "--source" && !name) name = value();
    else if (flag === "--global") global = true;
    else if (flag === "--project") projectRoot = resolve(value());
    else if (command === "update" && flag === "--check") check = true;
    else if (command === "update" && !flag.startsWith("-") && !pluginId) pluginId = flag;
    else usage();
  }
  if ((global && projectRoot) || (publicKey && !registry) || (name && registry)) usage();
  const scan = command === "scan";
  // Local copies without any registry are only worth reporting in a scan.
  const selected = (await routes(name, registry, publicKey, pluginId)).filter((r) => scan || r.source);
  if (!selected.length) invalid("No configured OXP registry matches this plugin and source");
  const run = await createOxpUpdateSession({
    mode: scan ? "scan" : check ? "check" : "apply",
    ...(global ? {} : { projectRoot: projectRoot ?? process.cwd() }),
  });
  const results: Omit<OxpManagementReport, "registry">[] = [];
  const errors: string[] = [];
  for (const { source, select } of selected) {
    try {
      const { registry: _registry, ...report } = await run({
        includesPlugin: select,
        ...(source ? { source } : {}),
        ...(pluginId ? { pluginId } : {}),
      });
      if (report.registryError) errors.push((source?.name ?? "default") + ": " + report.registryError);
      if (source) {
        for (const item of [...report.plugins, ...(report.registryOnly ?? [])])
          Object.assign(item, { source: source.name });
      }
      results.push(report);
    } catch (error) {
      if (selected.length === 1) throw error;
      errors.push((source?.name ?? "default") + ": " + String(error));
    }
  }
  const issues = [...new Map(results.flatMap((r) => r.issues).map((i) => [JSON.stringify(i), i])).values()];
  console.log(
    JSON.stringify(
      {
        ...results[0],
        plugins: results.flatMap((r) => r.plugins),
        issues,
        ...(scan ? { registryOnly: results.flatMap((r) => r.registryOnly ?? []) } : {}),
        ...(errors.length ? { registryError: errors.join("\n") } : {}),
      },
      null,
      2,
    ),
  );
  if (!scan && (issues.length || errors.length))
    throw new OxitoneError(ErrorCode.PluginInstallFailed, "Some OXP packages need attention", {
      details: { issues, errors },
    });
}
