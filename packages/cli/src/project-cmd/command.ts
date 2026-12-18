import { resolve } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { checkProjectAtPath } from "./check.js";
import { upgradeProjectAtPath, type ProjectUpgradeOptions } from "./upgrade.js";

function parseProjectUpgradeArgs(argv: readonly string[]): ProjectUpgradeOptions {
  const options: ProjectUpgradeOptions = {
    targetPath: process.cwd(),
    dryRun: false,
    noInstall: false,
    noVerify: false,
    json: false,
  };
  let sawPath = false;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!;
    if (arg === "--dry-run") options.dryRun = true;
    else if (arg === "--no-install") options.noInstall = true;
    else if (arg === "--no-verify") options.noVerify = true;
    else if (arg === "--json") options.json = true;
    else if (arg === "--sdk-version") {
      const ver = argv[++i];
      if (!ver || ver.startsWith("-")) {
        throw new OxitoneError(ErrorCode.InvalidProject, "--sdk-version requires a SemVer version");
      }
      options.sdkVersion = ver.replace(/^v/, "");
    } else if (!arg.startsWith("-") && !sawPath) {
      options.targetPath = resolve(arg);
      sawPath = true;
    } else {
      throw new OxitoneError(ErrorCode.InvalidProject, `unknown project upgrade option: ${arg}`);
    }
  }
  return options;
}

export async function runProjectCommand(argv: readonly string[]): Promise<void> {
  const [sub, ...rest] = argv;
  if (!sub || sub === "--help" || sub === "-h") {
    console.log(
      "Usage: oxitone project check [path] [--json] | oxitone project upgrade [path] [--sdk-version <semver>] [--dry-run] [--no-install] [--no-verify] [--json]",
    );
    if (!sub) process.exit(2);
    return;
  }
  if (sub === "check") {
    let target = process.cwd();
    let jsonMode = false;
    for (const arg of rest) {
      if (arg === "--json") jsonMode = true;
      else if (!arg.startsWith("-")) target = resolve(arg);
      else throw new OxitoneError(ErrorCode.InvalidProject, `unknown project check option: ${arg}`);
    }
    const report = await checkProjectAtPath(target);
    if (jsonMode) {
      console.log(JSON.stringify(report, null, 2));
    } else if (report.ok) {
      console.log(`Project OK (${report.kind}): ${report.path} [CLI ${report.cliVersion}]`);
      for (const warning of report.issues) {
        console.log(`  warning [${warning.code}]: ${warning.message}`);
      }
    } else {
      console.error(`Project check failed (${report.kind}): ${report.path}`);
      for (const issue of report.issues) {
        console.error(
          `  ${issue.severity} [${issue.code}]: ${issue.message}${issue.remediation ? ` -> ${issue.remediation}` : ""}`,
        );
      }
    }
    if (!report.ok) process.exitCode = 1;
    return;
  }
  if (sub === "upgrade") {
    const options = parseProjectUpgradeArgs(rest);
    const result = await upgradeProjectAtPath(options);
    if (options.json) console.log(JSON.stringify(result, null, 2));
    else
      console.log(
        `${String(result.action).toUpperCase()}: ${String(result.path)} -> oxitone ${String(result.targetRange ?? "")}`.trim(),
      );
    return;
  }
  throw new OxitoneError(ErrorCode.InvalidProject, `unknown project subcommand: ${sub}`);
}
