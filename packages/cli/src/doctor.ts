import { existsSync, readFileSync } from "node:fs";
import { access } from "node:fs/promises";
import { constants } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createEngine, dispose, getNativeAddonInfo, listOutputDevices } from "@oxitone/native";
import { checkToolchainCompatibility, ErrorCode, OxitoneError } from "@oxitone/protocol";
import { resolveViewerPath } from "./preview/launch.js";
import { checkProjectAtPath, type ProjectCheckReport } from "./project-cmd/check.js";
import { cliPackageVersion } from "./source/files/project-compatibility.js";
import { SOURCE_PROJECT_MANIFEST } from "./source/files/project-config.js";
import { detectInstallProvenance } from "./upgrade/provenance.js";

export interface DoctorComponentStatus {
  readonly available: boolean;
  readonly path?: string;
  readonly version?: string;
  readonly protocolVersion?: string;
}

export interface DoctorIssue {
  readonly severity: "error" | "warning";
  readonly component: string;
  readonly message: string;
  readonly remediation?: string;
}

const CLI_ENTRY = fileURLToPath(new URL("../dist/index.js", import.meta.url));
const REPO_ROOT = fileURLToPath(new URL("../../..", import.meta.url));

function readAppBundleVersion(viewerPath: string): string | undefined {
  const plistPath = viewerPath.endsWith(".app")
    ? join(viewerPath, "Contents", "Info.plist")
    : join(dirname(dirname(viewerPath)), "Info.plist");
  if (!existsSync(plistPath)) return undefined;
  try {
    const plist = readFileSync(plistPath, "utf8");
    const match = /<key>CFBundleShortVersionString<\/key>\s*<string>([^<]+)<\/string>/.exec(plist);
    return match?.[1]?.trim();
  } catch {
    return undefined;
  }
}

async function probeVst3HostPath(): Promise<string | undefined> {
  if (process.platform !== "darwin") return undefined;
  const candidates: string[] = [];
  if (process.env.OXITONE_VST3_HOST_PATH) {
    candidates.push(process.env.OXITONE_VST3_HOST_PATH);
  }
  try {
    const req = createRequire(import.meta.url);
    const pkgJson = req.resolve(`@oxitone/vst3-host-darwin-${process.arch}/package.json`);
    candidates.push(join(dirname(pkgJson), "bin", "oxitone-vst3-host"));
  } catch {
    /* Optional platform package may not be installed. */
  }
  candidates.push(
    join(REPO_ROOT, "target", "release", "oxitone-vst3-host"),
    join(REPO_ROOT, "target", "debug", "oxitone-vst3-host"),
  );
  for (const candidate of candidates) {
    try {
      await access(candidate, constants.X_OK);
      return candidate;
    } catch {
      continue;
    }
  }
  return undefined;
}

export function parseDoctorArgs(argv: readonly string[]): { projectPath?: string } {
  let projectPath: string | undefined;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!;
    if (arg === "--project") {
      const value = argv[++i];
      if (!value || value.startsWith("-")) {
        throw new OxitoneError(ErrorCode.InvalidProject, "--project requires a directory or manifest path");
      }
      projectPath = resolve(value);
    } else if (!arg.startsWith("-") && !projectPath) {
      projectPath = resolve(arg);
    } else {
      throw new OxitoneError(ErrorCode.InvalidProject, `unknown doctor option: ${arg}`);
    }
  }
  return { ...(projectPath ? { projectPath } : {}) };
}

export async function runDoctorCommand(argv: readonly string[]): Promise<void> {
  const { projectPath } = parseDoctorArgs(argv);
  const cliVersion = cliPackageVersion();
  const provenance = detectInstallProvenance();
  const issues: DoctorIssue[] = [];

  const engine = createEngine();
  let devices;
  let protocolVersion: string;
  try {
    protocolVersion = engine.protocolVersion;
    devices = listOutputDevices();
  } finally {
    dispose(engine);
  }

  const addonInfo = getNativeAddonInfo();
  let previewStatus: DoctorComponentStatus;
  try {
    const viewerPath = await resolveViewerPath();
    const viewerVersion = readAppBundleVersion(viewerPath);
    previewStatus = {
      available: true,
      path: viewerPath,
      ...(viewerVersion ? { version: viewerVersion } : {}),
    };
    if (viewerVersion) {
      const forward = checkToolchainCompatibility(cliVersion, viewerVersion);
      const reverse = checkToolchainCompatibility(viewerVersion, cliVersion);
      if (!forward.compatible || !reverse.compatible) {
        issues.push({
          severity: "warning",
          component: "previewApp",
          message: `Oxitone Preview.app version (${viewerVersion} at ${viewerPath}) differs from CLI version (${cliVersion})`,
          remediation: provenance.upgradeCommand,
        });
      }
    }
  } catch {
    previewStatus = { available: false };
  }

  const vst3Path = await probeVst3HostPath();
  const vst3Status: DoctorComponentStatus = vst3Path ? { available: true, path: vst3Path } : { available: false };

  let projectReport: ProjectCheckReport | undefined;
  const implicitProjectCandidate =
    projectPath ??
    (existsSync(join(process.cwd(), SOURCE_PROJECT_MANIFEST)) || existsSync(join(process.cwd(), "oxitone.project.json"))
      ? process.cwd()
      : undefined);

  if (implicitProjectCandidate) {
    projectReport = await checkProjectAtPath(implicitProjectCandidate, cliVersion);
    for (const issue of projectReport.issues) {
      issues.push({
        severity: issue.severity,
        component: "project",
        message: issue.message,
        ...(issue.remediation ? { remediation: issue.remediation } : {}),
      });
    }
  }

  const output = {
    version: cliVersion,
    protocolVersion,
    channel: provenance.channel,
    upgradeCommand: provenance.upgradeCommand,
    components: {
      cli: { available: true, version: cliVersion, path: CLI_ENTRY },
      nativeAddon: {
        available: true,
        path: addonInfo.path,
        protocolVersion: addonInfo.protocolVersion,
        ...(addonInfo.engineVersion ? { version: addonInfo.engineVersion } : {}),
      },
      previewApp: previewStatus,
      vst3Host: vst3Status,
    },
    ...(projectReport ? { project: projectReport } : {}),
    issues,
    devices,
  };

  console.log(JSON.stringify(output, null, 2));
  if (projectPath && projectReport && !projectReport.ok) {
    process.exitCode = 1;
  }
}
