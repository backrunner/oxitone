import { execFileSync } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import {
  downloadOxpNpm,
  fetchOxpRelease,
  packOxpNpm,
  parseOxpPackageSpec,
  publishOxpNpm,
  readOxpRegistry,
  revokedOxp,
} from "@oxitone/oxp";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { profiles, invalid } from "./sources.js";
import { readSettings } from "./settings.js";

export const npmHelp = [
  "  oxitone oxp login",
  "  oxitone oxp publish <plugin.oxp> --repository <owner/repo> [--license-file <LICENSE>] [--dry-run | --stage] [--provenance] [--out <directory>]",
  "  oxitone oxp install @scope/oxp-name@version [--global | --project <dir>] [--no-manifest]",
];

async function temp<T>(fn: (dir: string) => Promise<T>) {
  const directory = await mkdtemp(join(tmpdir(), "oxp-npm-"));
  try {
    return await fn(directory);
  } finally {
    await rm(directory, { force: true, recursive: true });
  }
}

export async function runNpm(command: string, args: string[], usage: () => never) {
  if (command === "login") {
    if (args.length) usage();
    return temp(async (cwd) => {
      execFileSync("npm", ["login", "--registry=https://registry.npmjs.org/"], { cwd, stdio: "inherit" });
    });
  }
  const input = args[0];
  if (!input || input.startsWith("-")) usage();
  let repository: string | undefined;
  let licensePath: string | undefined;
  let out: string | undefined;
  let dry = false,
    stage = false,
    provenance = false;
  for (let i = 1; i < args.length; i++) {
    const value = () => {
      const next = args[++i];
      if (!next || next.startsWith("-")) usage();
      return next;
    };
    switch (args[i]) {
      case "--repository":
        repository = value();
        break;
      case "--license-file":
        licensePath = resolve(value());
        break;
      case "--out":
        out = resolve(value());
        break;
      case "--dry-run":
        dry = true;
        break;
      case "--stage":
        stage = true;
        break;
      case "--provenance":
        provenance = true;
        break;
      default:
        usage();
    }
  }
  if (!repository || (dry && stage)) usage();
  const options = { repository, ...(licensePath ? { licensePath } : {}) };
  const mode = dry ? "dry-run" : stage ? "stage" : "publish";
  await temp(async (directory) => {
    const { path, receipt } = await packOxpNpm(resolve(input), { ...options, outputDirectory: out ?? directory });
    if (mode !== "dry-run") {
      const { pluginId } = parseOxpPackageSpec(receipt.spec);
      if (profiles(await readSettings()).some((s) => s.plugins?.includes(pluginId)))
        invalid("Refusing public npm publication of a plugin bound to a named OXP registry");
    }
    await publishOxpNpm({ path, receipt }, mode, provenance);
    console.log(JSON.stringify({ mode, ...(out ? { path } : {}), receipt }));
  });
}

export async function installNpm(spec: string, install: (file: string) => Promise<void>) {
  const { pluginId, version } = parseOxpPackageSpec(spec);
  const sources = profiles(await readSettings());
  if (sources.some((s) => s.plugins?.includes(pluginId)))
    invalid("This plugin is bound to a private source. Use pluginId@version with --source");
  const source = sources.find((s) => s.name === "default");
  const registry = source ? await readOxpRegistry(source) : undefined;
  const reserved = pluginId.startsWith("oxitone.");
  const publisher = registry?.catalog?.publishers.find((p) => p.pluginId === pluginId);
  await temp(async (directory) => {
    if (reserved || publisher || (registry && revokedOxp(registry, pluginId, version))) {
      const release = registry?.releases.find((r) => r.pluginId === pluginId && r.pluginVersion === version);
      if (!source || !publisher || publisher.blocked || !release)
        throw new OxitoneError(
          ErrorCode.PluginInstallFailed,
          "A reviewed OXP registry release is required for " + spec,
        );
      const file = join(directory, pluginId + "@" + version + ".oxp");
      await fetchOxpRelease(source, release, file);
      return install(file);
    }
    console.error("Community OXP — unreviewed native code. Automatic catalog updates are disabled.");
    const { pkg } = await downloadOxpNpm(spec, directory);
    if (registry && revokedOxp(registry, pluginId, version, pkg.oxpSha256))
      throw new OxitoneError(ErrorCode.PluginInstallFailed, "OXP release was withdrawn");
    return install(pkg.path);
  });
}
