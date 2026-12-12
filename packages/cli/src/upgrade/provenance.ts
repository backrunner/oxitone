import { existsSync, readFileSync, realpathSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

export type InstallChannel = "homebrew" | "npm" | "standalone" | "checkout";
export type PackageManagerKind = "npm" | "pnpm" | "bun";

export interface InstallReceipt {
  readonly formatVersion: 1;
  readonly channel: InstallChannel;
  readonly version: string;
  readonly arch?: string;
  readonly installedAt?: string;
}

export interface DetectedProvenance {
  readonly channel: InstallChannel;
  readonly packageManager?: PackageManagerKind;
  readonly rootDir: string;
  readonly receiptPath?: string;
  readonly standaloneHome?: string;
  readonly upgradeCommand: string;
}

const DEFAULT_CLI_ENTRY = fileURLToPath(new URL("../../dist/index.js", import.meta.url));

function isInside(root: string, candidate: string): boolean {
  const rel = relative(root, candidate);
  return rel === "" || (rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel));
}

export function resolveStandaloneHome(env: NodeJS.ProcessEnv = process.env): string {
  const custom = env.OXITONE_HOME?.trim();
  if (custom) return resolve(custom);
  const xdg = env.XDG_DATA_HOME?.trim();
  if (xdg) return join(resolve(xdg), "oxitone");
  return join(homedir(), ".local", "share", "oxitone");
}

export function resolveStandaloneBinDir(env: NodeJS.ProcessEnv = process.env): string {
  const custom = env.OXITONE_BIN_DIR?.trim();
  if (custom) return resolve(custom);
  return join(homedir(), ".local", "bin");
}

function tryReadReceipt(candidatePath: string): InstallReceipt | undefined {
  if (!existsSync(candidatePath)) return undefined;
  try {
    const raw = JSON.parse(readFileSync(candidatePath, "utf8")) as Partial<InstallReceipt>;
    if (
      raw &&
      raw.formatVersion === 1 &&
      typeof raw.version === "string" &&
      (raw.channel === "homebrew" ||
        raw.channel === "npm" ||
        raw.channel === "standalone" ||
        raw.channel === "checkout")
    ) {
      return raw as InstallReceipt;
    }
  } catch {
    return undefined;
  }
  return undefined;
}

function detectPackageManagerFromPath(resolvedPath: string, env: NodeJS.ProcessEnv): PackageManagerKind {
  const override = env.OXITONE_PACKAGE_MANAGER?.trim();
  if (override === "pnpm" || override === "bun" || override === "npm") return override;
  const normalized = resolvedPath.replaceAll("\\", "/");
  if (normalized.includes("/pnpm/") || normalized.includes("/.pnpm/")) return "pnpm";
  if (normalized.includes("/.bun/")) return "bun";
  return "npm";
}

export function packageManagerUpgradeCommand(pm: PackageManagerKind, targetSpec = "latest"): string {
  if (pm === "pnpm") return `pnpm add -g @oxitone/cli@${targetSpec}`;
  if (pm === "bun") return `bun add -g @oxitone/cli@${targetSpec}`;
  return `npm install -g @oxitone/cli@${targetSpec}`;
}

export function detectInstallProvenance(
  options: {
    cliEntryPath?: string;
    explicitChannel?: string;
    env?: NodeJS.ProcessEnv;
  } = {},
): DetectedProvenance {
  const env = options.env ?? process.env;
  const rawEntry = resolve(options.cliEntryPath ?? DEFAULT_CLI_ENTRY);
  const realEntry = existsSync(rawEntry) ? realpathSync(rawEntry) : rawEntry;
  const cliRoot = dirname(dirname(realEntry));
  const standaloneHome = resolveStandaloneHome(env);

  const forced = (options.explicitChannel ?? env.OXITONE_INSTALL_CHANNEL)?.trim();
  if (forced && forced !== "auto") {
    if (forced === "homebrew") {
      return {
        channel: "homebrew",
        rootDir: cliRoot,
        upgradeCommand: "brew upgrade backrunner/tap/oxitone",
      };
    }
    if (forced === "standalone") {
      return {
        channel: "standalone",
        rootDir: standaloneHome,
        standaloneHome,
        upgradeCommand: "oxitone upgrade",
      };
    }
    if (forced === "npm") {
      const pm = detectPackageManagerFromPath(realEntry, env);
      return {
        channel: "npm",
        packageManager: pm,
        rootDir: cliRoot,
        upgradeCommand: packageManagerUpgradeCommand(pm),
      };
    }
    if (forced === "checkout") {
      return {
        channel: "checkout",
        rootDir: cliRoot,
        upgradeCommand: "git pull && pnpm build && pnpm install:cli",
      };
    }
  }

  for (const receiptCandidate of [
    join(cliRoot, "install-receipt.json"),
    join(dirname(cliRoot), "install-receipt.json"),
    join(dirname(dirname(cliRoot)), "install-receipt.json"),
  ]) {
    const receipt = tryReadReceipt(receiptCandidate);
    if (receipt) {
      if (receipt.channel === "homebrew") {
        return {
          channel: "homebrew",
          rootDir: dirname(receiptCandidate),
          receiptPath: receiptCandidate,
          upgradeCommand: "brew upgrade backrunner/tap/oxitone",
        };
      }
      if (receipt.channel === "standalone") {
        return {
          channel: "standalone",
          rootDir: dirname(receiptCandidate),
          receiptPath: receiptCandidate,
          standaloneHome,
          upgradeCommand: "oxitone upgrade",
        };
      }
      if (receipt.channel === "npm") {
        const pm = detectPackageManagerFromPath(realEntry, env);
        return {
          channel: "npm",
          packageManager: pm,
          rootDir: dirname(receiptCandidate),
          receiptPath: receiptCandidate,
          upgradeCommand: packageManagerUpgradeCommand(pm),
        };
      }
    }
  }

  const normalized = realEntry.replaceAll("\\", "/");
  if (normalized.includes("/Cellar/oxitone/") || normalized.includes("/homebrew/opt/oxitone/")) {
    return {
      channel: "homebrew",
      rootDir: cliRoot,
      upgradeCommand: "brew upgrade backrunner/tap/oxitone",
    };
  }

  const realStandaloneVersions = existsSync(join(standaloneHome, "versions"))
    ? realpathSync(join(standaloneHome, "versions"))
    : join(standaloneHome, "versions");
  if (isInside(realStandaloneVersions, realEntry)) {
    return {
      channel: "standalone",
      rootDir: dirname(cliRoot),
      standaloneHome,
      upgradeCommand: "oxitone upgrade",
    };
  }

  const candidateRepoRoot = resolve(cliRoot, "../..");
  if (
    !normalized.includes("/node_modules/") &&
    existsSync(join(candidateRepoRoot, "Cargo.toml")) &&
    existsSync(join(candidateRepoRoot, "pnpm-workspace.yaml"))
  ) {
    return {
      channel: "checkout",
      rootDir: candidateRepoRoot,
      upgradeCommand: "git pull && pnpm build && pnpm install:cli",
    };
  }

  const pm = detectPackageManagerFromPath(realEntry, env);
  return {
    channel: "npm",
    packageManager: pm,
    rootDir: cliRoot,
    upgradeCommand: packageManagerUpgradeCommand(pm),
  };
}
