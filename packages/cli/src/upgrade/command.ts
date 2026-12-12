import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { compareSemver, ErrorCode, OxitoneError, parseSemver } from "@oxitone/protocol";
import { cliPackageVersion } from "../source/files/project-compatibility.js";
import { refreshUpdateCheckCache, writeUpdateCheckCache } from "./notifier.js";
import {
  detectInstallProvenance,
  packageManagerUpgradeCommand,
  type InstallChannel,
  type PackageManagerKind,
} from "./provenance.js";
import { fetchExpectedArchiveSha256, fetchTargetRelease } from "./release-feed.js";
import { installStandaloneRelease, rollbackStandaloneRelease } from "./standalone-installer.js";

const execFileAsync = promisify(execFile);

export interface UpgradeOptions {
  checkOnly: boolean;
  rollback: boolean;
  refreshCache: boolean;
  json: boolean;
  targetVersion?: string;
  channelOverride?: string;
}

export function parseUpgradeArgs(argv: readonly string[]): UpgradeOptions {
  const options: UpgradeOptions = {
    checkOnly: false,
    rollback: false,
    refreshCache: false,
    json: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!;
    if (arg === "--check") options.checkOnly = true;
    else if (arg === "--rollback") options.rollback = true;
    else if (arg === "--refresh-cache") options.refreshCache = true;
    else if (arg === "--json") options.json = true;
    else if (arg === "--yes" || arg === "-y") continue;
    else if (arg === "--version") {
      const value = argv[++i];
      if (!value || value.startsWith("-")) {
        throw new OxitoneError(ErrorCode.InvalidProject, "--version requires a SemVer version");
      }
      options.targetVersion = value.replace(/^v/, "");
    } else if (arg === "--channel") {
      const value = argv[++i];
      if (!value || !["auto", "homebrew", "npm", "standalone", "checkout"].includes(value)) {
        throw new OxitoneError(
          ErrorCode.InvalidProject,
          "--channel must be one of auto, homebrew, npm, standalone, or checkout",
        );
      }
      options.channelOverride = value;
    } else if (arg === "--help" || arg === "-h") {
      console.log(
        "Usage: oxitone upgrade [--check] [--rollback] [--version <semver>] [--channel <auto|homebrew|npm|standalone>] [--json]",
      );
      process.exit(0);
    } else {
      throw new OxitoneError(ErrorCode.InvalidProject, `unknown upgrade option: ${arg}`);
    }
  }
  return options;
}

async function runPackageManagerUpgrade(pm: PackageManagerKind, version: string): Promise<void> {
  if (!parseSemver(version)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid target SemVer version: ${version}`);
  }
  const spec = `@oxitone/cli@${version}`;
  const args = pm === "npm" ? ["install", "-g", spec] : ["add", "-g", spec];
  await execFileAsync(pm, args, { timeout: 180_000, maxBuffer: 4 * 1024 * 1024 });
}

async function runHomebrewUpgrade(): Promise<void> {
  await execFileAsync("brew", ["upgrade", "backrunner/tap/oxitone"], {
    timeout: 300_000,
    maxBuffer: 4 * 1024 * 1024,
  });
}

function emitOutput(payload: Record<string, unknown>, jsonMode: boolean, summary: string): void {
  if (jsonMode) console.log(JSON.stringify(payload, null, 2));
  else console.log(summary);
}

export async function runUpgradeCommand(argv: readonly string[], env: NodeJS.ProcessEnv = process.env): Promise<void> {
  const options = parseUpgradeArgs(argv);
  if (options.refreshCache) {
    await refreshUpdateCheckCache(env).catch(() => undefined);
    return;
  }

  const currentVersion = cliPackageVersion();
  const provenance = detectInstallProvenance({
    ...(options.channelOverride ? { explicitChannel: options.channelOverride } : {}),
    env,
  });

  if (options.rollback) {
    if (provenance.channel !== "standalone") {
      throw new OxitoneError(
        ErrorCode.InvalidProject,
        `automatic rollback applies to standalone installs; current channel is ${provenance.channel} (reinstall an earlier version via ${provenance.channel === "homebrew" ? "brew" : (provenance.packageManager ?? "npm")})`,
      );
    }
    const rolledBack = await rollbackStandaloneRelease(env);
    emitOutput(
      {
        action: "rollback",
        channel: provenance.channel,
        previousVersion: rolledBack.previousVersion ?? currentVersion,
        activeVersion: rolledBack.version,
        installDir: rolledBack.installDir,
        executablePath: rolledBack.executablePath,
      },
      options.json,
      `Rolled back Oxitone to ${rolledBack.version} (${rolledBack.executablePath})`,
    );
    return;
  }

  const release = await fetchTargetRelease({
    channel: provenance.channel,
    ...(options.targetVersion ? { targetVersion: options.targetVersion } : {}),
    env,
  });
  if (!options.targetVersion) {
    writeUpdateCheckCache(release.version, Date.now(), env);
  }

  const parsedCurrent = parseSemver(currentVersion);
  const parsedTarget = parseSemver(release.version);
  const updateAvailable =
    parsedCurrent && parsedTarget
      ? options.targetVersion
        ? compareSemver(parsedTarget, parsedCurrent) !== 0
        : compareSemver(parsedTarget, parsedCurrent) > 0
      : release.version !== currentVersion;

  const recommendedCommand =
    provenance.channel === "npm"
      ? packageManagerUpgradeCommand(provenance.packageManager ?? "npm", release.version)
      : provenance.upgradeCommand;

  if (options.checkOnly) {
    emitOutput(
      {
        channel: provenance.channel,
        ...(provenance.packageManager ? { packageManager: provenance.packageManager } : {}),
        currentVersion,
        latestVersion: release.version,
        upToDate: !updateAvailable,
        updateAvailable,
        command: recommendedCommand,
      },
      options.json,
      updateAvailable
        ? `Update available (${provenance.channel}): ${currentVersion} -> ${release.version}\nRun: ${recommendedCommand}`
        : `Oxitone ${currentVersion} is up to date (${provenance.channel}).`,
    );
    return;
  }

  if (provenance.channel === ("checkout" as InstallChannel)) {
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      `cannot self-upgrade a git workspace checkout (${provenance.rootDir}); run \`git pull && pnpm build && pnpm install:cli\``,
      { details: { channel: "checkout", rootDir: provenance.rootDir } },
    );
  }

  if (!updateAvailable) {
    emitOutput(
      {
        action: "noop",
        channel: provenance.channel,
        currentVersion,
        targetVersion: release.version,
        upToDate: true,
      },
      options.json,
      `Oxitone ${currentVersion} is already up to date (${provenance.channel}).`,
    );
    return;
  }

  if (provenance.channel === "homebrew") {
    await runHomebrewUpgrade();
    emitOutput(
      {
        action: "upgraded",
        channel: "homebrew",
        previousVersion: currentVersion,
        targetVersion: release.version,
      },
      options.json,
      `Upgraded Oxitone via Homebrew (${currentVersion} -> ${release.version}).`,
    );
    return;
  }

  if (provenance.channel === "npm") {
    const pm = provenance.packageManager ?? "npm";
    await runPackageManagerUpgrade(pm, release.version);
    emitOutput(
      {
        action: "upgraded",
        channel: "npm",
        packageManager: pm,
        previousVersion: currentVersion,
        targetVersion: release.version,
      },
      options.json,
      `Upgraded @oxitone/cli via ${pm} (${currentVersion} -> ${release.version}).`,
    );
    return;
  }

  if (!release.archiveUrl || !release.checksumsUrl || !release.archiveName) {
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `release ${release.tag} does not publish standalone macOS archive/checksums for darwin-${process.arch}`,
    );
  }
  const expectedSha256 = await fetchExpectedArchiveSha256(release.checksumsUrl, release.archiveName);
  const installed = await installStandaloneRelease({
    version: release.version,
    archiveUrl: release.archiveUrl,
    expectedSha256,
    env,
  });
  emitOutput(
    {
      action: "upgraded",
      channel: "standalone",
      previousVersion: installed.previousVersion ?? currentVersion,
      targetVersion: installed.version,
      installDir: installed.installDir,
      executablePath: installed.executablePath,
    },
    options.json,
    `Upgraded Oxitone standalone installation (${currentVersion} -> ${installed.version}) at ${installed.executablePath}`,
  );
}
