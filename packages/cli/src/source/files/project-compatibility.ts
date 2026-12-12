import { existsSync, readFileSync, realpathSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import {
  checkToolchainCompatibility,
  compareSemver,
  ErrorCode,
  isValidVersionRange,
  matchesVersionRange,
  OxitoneError,
  parseSemver,
  type SourceProjectConfig,
} from "@oxitone/protocol";

export interface LocalSdkPackage {
  readonly name: string;
  readonly version: string;
  readonly packageJsonPath: string;
}

export interface ProjectCompatibilityReport {
  readonly compatible: boolean;
  readonly cliVersion: string;
  readonly requiredOxitone?: string;
  readonly declaredDependencyRange?: string;
  readonly localPackages: readonly LocalSdkPackage[];
  readonly drift?: "patch" | "minor";
  readonly action?: "upgrade-oxitone" | "upgrade-project";
  readonly message?: string;
}

const CLI_PACKAGE_JSON = fileURLToPath(new URL("../../../package.json", import.meta.url));
const CLI_ROOT = dirname(CLI_PACKAGE_JSON);
const PROBED_PACKAGES = ["oxitone", "@oxitone/core"] as const;

export function cliPackageVersion(): string {
  const raw = JSON.parse(readFileSync(CLI_PACKAGE_JSON, "utf8")) as { version?: string };
  return raw.version ?? "0.0.0";
}

function isInside(root: string, target: string): boolean {
  const rel = relative(root, target);
  return rel === "" || (rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel));
}

function resolvePackageJsonFrom(req: ReturnType<typeof createRequire>, pkgName: string): string | undefined {
  try {
    return req.resolve(`${pkgName}/package.json`);
  } catch {
    try {
      let current = dirname(req.resolve(pkgName));
      while (true) {
        const candidate = join(current, "package.json");
        if (existsSync(candidate)) {
          const meta = JSON.parse(readFileSync(candidate, "utf8")) as { name?: string };
          if (meta.name === pkgName) return candidate;
        }
        const parent = dirname(current);
        if (parent === current) return undefined;
        current = parent;
      }
    } catch {
      return undefined;
    }
  }
}

export function discoverProjectLocalSdkPackages(projectRoot: string): LocalSdkPackage[] {
  const absRoot = resolve(projectRoot);
  if (!existsSync(absRoot)) return [];
  const req = createRequire(join(absRoot, "__oxitone_probe__.js"));
  const cliInternalModules = join(CLI_ROOT, "node_modules");
  const realCliModules = existsSync(cliInternalModules) ? realpathSync(cliInternalModules) : undefined;

  const found: LocalSdkPackage[] = [];
  const seenPaths = new Set<string>();
  for (const pkgName of PROBED_PACKAGES) {
    const pkgJsonPath = resolvePackageJsonFrom(req, pkgName);
    if (!pkgJsonPath || !existsSync(pkgJsonPath)) continue;
    const realPkgJson = realpathSync(pkgJsonPath);
    if (realCliModules && isInside(realCliModules, realPkgJson)) continue;
    if (seenPaths.has(realPkgJson)) continue;
    seenPaths.add(realPkgJson);
    try {
      const parsed = JSON.parse(readFileSync(realPkgJson, "utf8")) as { name?: string; version?: string };
      if (typeof parsed.version === "string" && parsed.version.length > 0) {
        found.push({
          name: parsed.name ?? pkgName,
          version: parsed.version,
          packageJsonPath: pkgJsonPath,
        });
      }
    } catch {
      /* Corrupt package.json surfaces during normal module bundling. */
    }
  }
  return found;
}

function readDeclaredOxitoneDependencyRange(projectRoot: string): string | undefined {
  const pkgJsonPath = join(resolve(projectRoot), "package.json");
  if (!existsSync(pkgJsonPath)) return undefined;
  try {
    const raw = JSON.parse(readFileSync(pkgJsonPath, "utf8")) as Record<string, Record<string, unknown> | undefined>;
    for (const block of ["dependencies", "devDependencies", "peerDependencies"]) {
      const section = raw[block];
      if (!section || typeof section !== "object") continue;
      for (const name of PROBED_PACKAGES) {
        const spec = section[name];
        if (typeof spec === "string" && isValidVersionRange(spec)) return spec;
      }
    }
  } catch {
    return undefined;
  }
  return undefined;
}

function inferRangeRemediation(hostVersion: string, range: string): "upgrade-oxitone" | "upgrade-project" {
  const host = parseSemver(hostVersion);
  const firstSemverMatch = /(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)/.exec(range);
  const target = firstSemverMatch ? parseSemver(firstSemverMatch[1]!) : undefined;
  if (host && target && compareSemver(target, host) > 0) return "upgrade-oxitone";
  return "upgrade-project";
}

export function inspectSourceProjectCompatibility(
  projectRoot: string,
  config?: SourceProjectConfig,
  hostVersion = cliPackageVersion(),
): ProjectCompatibilityReport {
  const localPackages = discoverProjectLocalSdkPackages(projectRoot);
  const requiredOxitone = config?.oxitone;
  const declaredDependencyRange = readDeclaredOxitoneDependencyRange(projectRoot);

  if (requiredOxitone !== undefined) {
    if (!matchesVersionRange(hostVersion, requiredOxitone)) {
      const action = inferRangeRemediation(hostVersion, requiredOxitone);
      const hint = action === "upgrade-oxitone" ? "run `oxitone upgrade`" : "run `oxitone project upgrade`";
      return {
        compatible: false,
        cliVersion: hostVersion,
        requiredOxitone,
        ...(declaredDependencyRange ? { declaredDependencyRange } : {}),
        localPackages,
        action,
        message: `project oxitone.json requires oxitone ${JSON.stringify(requiredOxitone)}, which is incompatible with Oxitone CLI ${hostVersion} (${hint})`,
      };
    }
    for (const pkg of localPackages) {
      if (!matchesVersionRange(pkg.version, requiredOxitone)) {
        return {
          compatible: false,
          cliVersion: hostVersion,
          requiredOxitone,
          ...(declaredDependencyRange ? { declaredDependencyRange } : {}),
          localPackages,
          action: "upgrade-project",
          message: `installed ${pkg.name}@${pkg.version} does not satisfy oxitone.json constraint ${JSON.stringify(requiredOxitone)} (run \`oxitone project upgrade\`)`,
        };
      }
    }
  }

  let drift: "patch" | "minor" | undefined;
  for (const pkg of localPackages) {
    const check = checkToolchainCompatibility(hostVersion, pkg.version);
    if (!check.compatible) {
      return {
        compatible: false,
        cliVersion: hostVersion,
        ...(requiredOxitone ? { requiredOxitone } : {}),
        ...(declaredDependencyRange ? { declaredDependencyRange } : {}),
        localPackages,
        action: check.action,
        message: check.reason,
      };
    }
    if (check.drift === "minor") drift = "minor";
    else if (check.drift === "patch" && !drift) drift = "patch";
  }

  if (
    localPackages.length === 0 &&
    declaredDependencyRange &&
    !matchesVersionRange(hostVersion, declaredDependencyRange)
  ) {
    const action = inferRangeRemediation(hostVersion, declaredDependencyRange);
    const hint =
      action === "upgrade-oxitone"
        ? "run `oxitone upgrade` or install project dependencies"
        : "run `oxitone project upgrade`";
    return {
      compatible: false,
      cliVersion: hostVersion,
      ...(requiredOxitone ? { requiredOxitone } : {}),
      declaredDependencyRange,
      localPackages,
      action,
      message: `project package.json declares oxitone ${JSON.stringify(declaredDependencyRange)}, which is incompatible with fallback Oxitone CLI ${hostVersion} (${hint})`,
    };
  }

  return {
    compatible: true,
    cliVersion: hostVersion,
    ...(requiredOxitone ? { requiredOxitone } : {}),
    ...(declaredDependencyRange ? { declaredDependencyRange } : {}),
    localPackages,
    ...(drift ? { drift } : {}),
  };
}

export function assertSourceProjectCompatibility(
  projectRoot: string,
  config?: SourceProjectConfig,
  hostVersion = cliPackageVersion(),
): ProjectCompatibilityReport {
  const report = inspectSourceProjectCompatibility(projectRoot, config, hostVersion);
  if (!report.compatible) {
    throw new OxitoneError(ErrorCode.ProtocolVersionUnsupported, report.message ?? "incompatible project version", {
      details: {
        path: join(resolve(projectRoot), "oxitone.json"),
        cliVersion: report.cliVersion,
        ...(report.requiredOxitone ? { requiredOxitone: report.requiredOxitone } : {}),
        ...(report.declaredDependencyRange ? { declaredDependencyRange: report.declaredDependencyRange } : {}),
        ...(report.action ? { action: report.action } : {}),
        localPackages: report.localPackages.map((pkg) => ({ name: pkg.name, version: pkg.version })),
      },
    });
  }
  return report;
}
