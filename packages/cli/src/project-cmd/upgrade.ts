import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, open, readFile, rename, rm, unlink, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { promisify } from "node:util";
import { generateProjectPluginsDts, resolveProjectOxpDependencies } from "@oxitone/oxp";
import { ErrorCode, OxitoneError, parseSemver } from "@oxitone/protocol";
import { ProjectDocument } from "../source/document/project-document.js";
import { cliPackageVersion } from "../source/files/project-compatibility.js";
import { resolveSourceProject, SOURCE_PROJECT_MANIFEST } from "../source/files/project-config.js";
import { checkProjectAtPath } from "./check.js";

const execFileAsync = promisify(execFile);

interface ProjectUpgradeOptions {
  targetPath: string;
  sdkVersion?: string;
  dryRun: boolean;
  noInstall: boolean;
  noVerify: boolean;
  json: boolean;
}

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

async function atomicWriteText(filePath: string, text: string): Promise<void> {
  const temp = `${filePath}.${randomUUID()}.tmp`;
  try {
    const handle = await open(temp, "wx");
    try {
      await handle.writeFile(text, "utf8");
      await handle.sync();
    } finally {
      await handle.close();
    }
    await rename(temp, filePath);
    const dir = await open(dirname(filePath), "r");
    try {
      await dir.sync();
    } finally {
      await dir.close();
    }
  } finally {
    await unlink(temp).catch(() => {});
  }
}

function detectProjectPackageManager(projectRoot: string): "pnpm" | "bun" | "npm" {
  const override = process.env.OXITONE_PACKAGE_MANAGER?.trim();
  if (override === "pnpm" || override === "bun" || override === "npm") return override;
  if (existsSync(join(projectRoot, "pnpm-lock.yaml"))) return "pnpm";
  if (existsSync(join(projectRoot, "bun.lock")) || existsSync(join(projectRoot, "bun.lockb"))) return "bun";
  return "npm";
}

function isFirstPartyPackage(name: string): boolean {
  return name === "oxitone" || name.startsWith("@oxitone/");
}

function isProtocolSpec(spec: string): boolean {
  return spec.startsWith("workspace:") || spec.startsWith("file:") || spec.startsWith("link:");
}

export async function upgradeProjectAtPath(options: ProjectUpgradeOptions): Promise<Record<string, unknown>> {
  const targetVersion = options.sdkVersion ?? cliPackageVersion();
  if (!parseSemver(targetVersion)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid target SDK SemVer version: ${targetVersion}`);
  }
  const targetRange = `^${targetVersion}`;

  if (
    existsSync(join(options.targetPath, "oxitone.project.json")) &&
    !existsSync(join(options.targetPath, SOURCE_PROJECT_MANIFEST))
  ) {
    const check = await checkProjectAtPath(options.targetPath, targetVersion);
    if (!check.ok) {
      throw new OxitoneError(
        ErrorCode.ProtocolVersionUnsupported,
        check.issues[0]?.message ?? "incompatible portable project",
      );
    }
    return {
      action: "noop",
      kind: "portable",
      path: options.targetPath,
      formatVersion: check.formatVersion,
      message: "Portable project manifest format 1.0 is current; no file migration required.",
    };
  }

  const journalPath = join(options.targetPath, ".oxitone-source-save", "journal.json");
  if (existsSync(journalPath)) {
    throw new OxitoneError(
      ErrorCode.SourceChanged,
      `unrecovered source save journal exists at ${journalPath}; open the project in \`oxitone daw\` to recover before upgrading (recovery data preserved)`,
      { details: { path: journalPath } },
    );
  }

  const resolved = await resolveSourceProject(options.targetPath);
  const projectRoot = resolved.projectRoot;
  const rootJournalPath = join(projectRoot, ".oxitone-source-save", "journal.json");
  if (existsSync(rootJournalPath)) {
    throw new OxitoneError(
      ErrorCode.SourceChanged,
      `unrecovered source save journal exists at ${rootJournalPath}; open the project in \`oxitone daw\` to recover before upgrading (recovery data preserved)`,
      { details: { path: rootJournalPath } },
    );
  }

  const updatedFiles: string[] = [];
  const snapshots = new Map<string, string | undefined>();
  const recordOriginal = async (path: string) => {
    if (snapshots.has(path)) return;
    snapshots.set(path, existsSync(path) ? await readFile(path, "utf8") : undefined);
  };

  const pkgJsonPath = join(projectRoot, "package.json");
  let nextPkgText: string | undefined;
  let hasExternalDeps = false;
  if (existsSync(pkgJsonPath)) {
    await recordOriginal(pkgJsonPath);
    const pkg = JSON.parse(snapshots.get(pkgJsonPath)!) as Record<string, unknown>;
    let changed = false;
    for (const block of ["dependencies", "devDependencies", "peerDependencies"]) {
      const deps = pkg[block] as Record<string, unknown> | undefined;
      if (!deps || typeof deps !== "object") continue;
      for (const [depName, spec] of Object.entries(deps)) {
        if (!isFirstPartyPackage(depName) || typeof spec !== "string" || isProtocolSpec(spec)) continue;
        hasExternalDeps = true;
        if (spec !== targetRange) {
          deps[depName] = targetRange;
          changed = true;
        }
      }
    }
    if (changed) {
      nextPkgText = `${JSON.stringify(pkg, null, 2)}\n`;
      updatedFiles.push(pkgJsonPath);
    }
  }

  const manifestPath = resolved.manifestPath ?? join(projectRoot, SOURCE_PROJECT_MANIFEST);
  let nextManifestText: string | undefined;
  if (existsSync(manifestPath)) {
    await recordOriginal(manifestPath);
    const manifest = JSON.parse(snapshots.get(manifestPath)!) as Record<string, unknown>;
    if (manifest.oxitone !== targetRange) {
      const reordered: Record<string, unknown> = {
        formatVersion: manifest.formatVersion,
        oxitone: targetRange,
      };
      for (const [key, value] of Object.entries(manifest)) {
        if (key !== "formatVersion" && key !== "oxitone") reordered[key] = value;
      }
      nextManifestText = `${JSON.stringify(reordered, null, 2)}\n`;
      updatedFiles.push(manifestPath);
    }
  }

  if (options.dryRun) {
    return {
      action: "dry-run",
      kind: "source",
      path: projectRoot,
      targetRange,
      updatedFiles,
    };
  }

  for (const lockName of ["pnpm-lock.yaml", "package-lock.json", "bun.lock"]) {
    await recordOriginal(join(projectRoot, lockName));
  }

  try {
    if (nextPkgText !== undefined) await atomicWriteText(pkgJsonPath, nextPkgText);
    if (nextManifestText !== undefined) await atomicWriteText(manifestPath, nextManifestText);

    if (!options.noInstall && hasExternalDeps && nextPkgText !== undefined) {
      const pm = detectProjectPackageManager(projectRoot);
      await execFileAsync(pm, ["install"], {
        cwd: projectRoot,
        timeout: 180_000,
        maxBuffer: 4 * 1024 * 1024,
      });
    }

    if (resolved.config?.plugins?.dependencies && Object.keys(resolved.config.plugins.dependencies).length > 0) {
      const deps = await resolveProjectOxpDependencies(projectRoot, resolved.config);
      const dts = generateProjectPluginsDts(deps.map((dep) => dep.manifest));
      await mkdir(join(projectRoot, ".oxitone"), { recursive: true });
      await atomicWriteText(join(projectRoot, ".oxitone", "plugins.d.ts"), dts);
    }

    if (!options.noVerify) {
      const doc = await ProjectDocument.open({ entry: resolved.entry, projectRoot });
      try {
        if (doc.view.status === "invalid") {
          throw new OxitoneError(
            ErrorCode.DraftInvalid,
            `upgraded project failed validation: ${doc.view.diagnostic?.message ?? "invalid draft"}`,
          );
        }
      } finally {
        doc.close();
      }
    }
  } catch (error) {
    for (const [path, original] of snapshots) {
      if (original === undefined) await rm(path, { force: true }).catch(() => {});
      else await writeFile(path, original, "utf8").catch(() => {});
    }
    throw error;
  }

  return {
    action: updatedFiles.length > 0 ? "upgraded" : "verified",
    kind: "source",
    path: projectRoot,
    targetRange,
    updatedFiles,
    verified: !options.noVerify,
  };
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
