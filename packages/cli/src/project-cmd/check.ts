import { existsSync } from "node:fs";
import { lstat, readFile } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { loadProject } from "@oxitone/core";
import { resolveProjectOxpDependencies } from "@oxitone/oxp";
import {
  compareSemver,
  decodeProjectSnapshot,
  ErrorCode,
  OxitoneError,
  parseSemver,
  PROJECT_FORMAT_VERSION,
  PROTOCOL_VERSION,
  SOURCE_PROJECT_FORMAT_VERSION,
} from "@oxitone/protocol";
import {
  cliPackageVersion,
  inspectSourceProjectCompatibility,
  type LocalSdkPackage,
} from "../source/files/project-compatibility.js";
import { resolveSourceProject, SOURCE_PROJECT_MANIFEST } from "../source/files/project-config.js";
import { readJournal } from "../source/save/save-journal.js";
import { isOxi } from "../source/archive/format.js";
import { withSourceDirectory } from "../source/archive/session.js";

export interface ProjectIssue {
  readonly severity: "error" | "warning";
  readonly code: string;
  readonly message: string;
  readonly remediation?: string;
}

export interface ProjectCheckReport {
  readonly ok: boolean;
  readonly kind: "source" | "portable" | "snapshot" | "archive";
  readonly path: string;
  readonly cliVersion: string;
  readonly supportedProtocolVersion: string;
  readonly formatVersion?: string | number;
  readonly projectProtocolVersion?: string;
  readonly requiredOxitone?: string;
  readonly localPackages?: readonly LocalSdkPackage[];
  readonly recoveryJournalState?: "clean" | "pending-recovery" | "unsupported-or-corrupt";
  readonly issues: readonly ProjectIssue[];
}

const PORTABLE_MANIFEST = "oxitone.project.json";

async function inspectRecoveryJournal(projectRoot: string): Promise<{
  state: "clean" | "pending-recovery" | "unsupported-or-corrupt";
  issue?: ProjectIssue;
}> {
  const saveDir = join(projectRoot, ".oxitone-source-save");
  const journalFile = join(saveDir, "journal.json");
  if (!existsSync(journalFile)) return { state: "clean" };
  try {
    const journal = await readJournal(saveDir);
    if (!journal) return { state: "clean" };
    return {
      state: "pending-recovery",
      issue: {
        severity: "warning",
        code: ErrorCode.SourceChanged,
        message: `unrecovered source save journal (phase=${journal.phase}, files=${journal.files.length}) present at ${journalFile}`,
        remediation: "open the project in `oxitone daw` to complete journal recovery before upgrading",
      },
    };
  } catch (error) {
    return {
      state: "unsupported-or-corrupt",
      issue: {
        severity: "error",
        code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.SourceChanged,
        message: `unsupported or corrupt recovery journal preserved untouched at ${journalFile}: ${error instanceof Error ? error.message : String(error)}`,
        remediation:
          "inspect `.oxitone-source-save/journal.json` manually; Oxitone never deletes unsupported recovery data",
      },
    };
  }
}

async function checkPortableOrSnapshot(inputPath: string, isSnapshotFile: boolean): Promise<ProjectCheckReport> {
  const cliVersion = cliPackageVersion();
  const issues: ProjectIssue[] = [];
  let formatVersion: string | undefined;
  let projectProtocolVersion: string | undefined;
  try {
    if (isSnapshotFile) {
      const text = await readFile(inputPath, "utf8");
      const snap = decodeProjectSnapshot(text);
      projectProtocolVersion = snap.protocolVersion;
    } else {
      const dir = basename(inputPath) === PORTABLE_MANIFEST ? dirname(inputPath) : inputPath;
      const loaded = await loadProject(dir);
      formatVersion = PROJECT_FORMAT_VERSION;
      projectProtocolVersion = loaded.snapshot.protocolVersion;
    }
  } catch (error) {
    const code = OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.InvalidProject;
    const action = OxitoneError.isOxitoneError(error) ? (error.details?.action as string | undefined) : undefined;
    issues.push({
      severity: "error",
      code,
      message: error instanceof Error ? error.message : String(error),
      ...(action === "upgrade-oxitone" ? { remediation: "oxitone upgrade" } : {}),
    });
  }
  return {
    ok: !issues.some((issue) => issue.severity === "error"),
    kind: isSnapshotFile ? "snapshot" : "portable",
    path: inputPath,
    cliVersion,
    supportedProtocolVersion: PROTOCOL_VERSION,
    ...(formatVersion ? { formatVersion } : {}),
    ...(projectProtocolVersion ? { projectProtocolVersion } : {}),
    issues,
  };
}

export async function checkProjectAtPath(
  targetInput = process.cwd(),
  hostVersion = cliPackageVersion(),
): Promise<ProjectCheckReport> {
  const resolved = resolve(targetInput);
  if (isOxi(resolved)) {
    try {
      const report = await withSourceDirectory(resolved, (root) => checkProjectAtPath(root, hostVersion));
      return { ...report, kind: "archive", path: resolved };
    } catch (error) {
      return {
        ok: false,
        kind: "archive",
        path: resolved,
        cliVersion: cliPackageVersion(),
        supportedProtocolVersion: PROTOCOL_VERSION,
        issues: [
          {
            severity: "error",
            code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.InvalidProject,
            message: error instanceof Error ? error.message : String(error),
          },
        ],
      };
    }
  }
  const info = await lstat(resolved).catch((cause) => {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `project path not found: ${resolved}`, { cause });
  });

  if (
    info.isDirectory() &&
    existsSync(join(resolved, PORTABLE_MANIFEST)) &&
    !existsSync(join(resolved, SOURCE_PROJECT_MANIFEST))
  ) {
    return checkPortableOrSnapshot(resolved, false);
  }
  if (info.isFile() && basename(resolved) === PORTABLE_MANIFEST) {
    return checkPortableOrSnapshot(resolved, false);
  }
  if (info.isFile() && resolved.endsWith(".json") && basename(resolved) !== SOURCE_PROJECT_MANIFEST) {
    return checkPortableOrSnapshot(resolved, true);
  }

  const issues: ProjectIssue[] = [];
  let projectRoot = info.isDirectory() ? resolved : dirname(resolved);
  let formatVersion: number | undefined;
  let requiredOxitone: string | undefined;

  let resolvedSource;
  try {
    resolvedSource = await resolveSourceProject(resolved);
    projectRoot = resolvedSource.projectRoot;
    if (resolvedSource.config) {
      formatVersion = SOURCE_PROJECT_FORMAT_VERSION;
      requiredOxitone = resolvedSource.config.oxitone;
    }
  } catch (error) {
    const code = OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.InvalidProject;
    issues.push({
      severity: "error",
      code,
      message: error instanceof Error ? error.message : String(error),
      ...(code === ErrorCode.ProtocolVersionUnsupported ? { remediation: "oxitone upgrade" } : {}),
    });
  }

  const journalStatus = await inspectRecoveryJournal(projectRoot);
  if (journalStatus.issue) issues.push(journalStatus.issue);

  const compat = inspectSourceProjectCompatibility(projectRoot, resolvedSource?.config, hostVersion);
  const localPackages: readonly LocalSdkPackage[] = compat.localPackages;
  if (!compat.compatible) {
    issues.push({
      severity: "error",
      code: ErrorCode.ProtocolVersionUnsupported,
      message: compat.message ?? "incompatible project SDK version",
      remediation: compat.action === "upgrade-oxitone" ? "oxitone upgrade" : "oxitone project upgrade",
    });
  } else if (compat.drift) {
    issues.push({
      severity: "warning",
      code: "VersionDrift",
      message: `project SDK version differs by ${compat.drift} from Oxitone CLI ${hostVersion}`,
      remediation: "oxitone project upgrade",
    });
  }

  if (resolvedSource?.config?.plugins?.dependencies) {
    try {
      const deps = await resolveProjectOxpDependencies(projectRoot, resolvedSource.config);
      const parsedHost = parseSemver(hostVersion);
      for (const dep of deps) {
        const minHost = parseSemver(dep.manifest.plugin.minHostVersion);
        if (parsedHost && minHost && compareSemver(minHost, parsedHost) > 0) {
          issues.push({
            severity: "error",
            code: ErrorCode.PluginAbiMismatch,
            message: `OXP plugin ${dep.pluginId}@${dep.pluginVersion} requires host >= ${dep.manifest.plugin.minHostVersion} (current ${hostVersion})`,
            remediation: "oxitone upgrade",
          });
        }
      }
    } catch (error) {
      issues.push({
        severity: "error",
        code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.AssetUnavailable,
        message: error instanceof Error ? error.message : String(error),
      });
    }
  }

  return {
    ok: !issues.some((issue) => issue.severity === "error"),
    kind: "source",
    path: projectRoot,
    cliVersion: hostVersion,
    supportedProtocolVersion: PROTOCOL_VERSION,
    ...(formatVersion !== undefined ? { formatVersion } : {}),
    ...(requiredOxitone ? { requiredOxitone } : {}),
    localPackages,
    recoveryJournalState: journalStatus.state,
    issues,
  };
}
