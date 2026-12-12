import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

export const REPO_ROOT = fileURLToPath(new URL("../../", import.meta.url));
const DEPENDENCY_BLOCKS = ["dependencies", "optionalDependencies", "peerDependencies"];

export function isPlatformPackage(packageJson) {
  return Array.isArray(packageJson.os) && packageJson.os.length > 0;
}

export function discoverPublishablePackages(repoRoot = REPO_ROOT) {
  const packagesDir = join(repoRoot, "packages");
  const discovered = [];
  for (const entry of readdirSync(packagesDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const pkgDir = join(packagesDir, entry.name);
    const packageJsonPath = join(pkgDir, "package.json");
    if (!existsSync(packageJsonPath)) continue;
    const packageJson = JSON.parse(readFileSync(packageJsonPath, "utf8"));
    if (packageJson.private === true || !packageJson.name || !packageJson.version) continue;
    discovered.push({
      name: packageJson.name,
      version: packageJson.version,
      dirName: entry.name,
      path: pkgDir,
      relativePath: relative(repoRoot, pkgDir).replaceAll(sep, "/"),
      packageJsonPath,
      packageJson,
      platform: isPlatformPackage(packageJson),
      arch: Array.isArray(packageJson.cpu) ? packageJson.cpu[0] : undefined,
    });
  }
  return topologicalSort(discovered.sort((a, b) => a.name.localeCompare(b.name)));
}

export function topologicalSort(packages) {
  const byName = new Map(packages.map((pkg) => [pkg.name, pkg]));
  const sorted = [];
  const visiting = new Set();
  const visited = new Set();

  const visit = (pkg) => {
    if (visited.has(pkg.name)) return;
    if (visiting.has(pkg.name)) throw new Error(`Workspace dependency cycle detected at ${pkg.name}`);
    visiting.add(pkg.name);
    const deps = new Set();
    for (const block of DEPENDENCY_BLOCKS) {
      for (const depName of Object.keys(pkg.packageJson[block] ?? {})) {
        if (byName.has(depName)) deps.add(depName);
      }
    }
    for (const depName of [...deps].sort()) {
      visit(byName.get(depName));
    }
    visiting.delete(pkg.name);
    visited.add(pkg.name);
    sorted.push(pkg);
  };

  // Publish leaf platform binary packages before JS wrappers that reference them.
  const ordered = [...packages.filter((pkg) => pkg.platform), ...packages.filter((pkg) => !pkg.platform)];
  for (const pkg of ordered) visit(pkg);
  return sorted;
}

export function verifyWorkspaceVersion(expectedVersion, repoRoot = REPO_ROOT) {
  const mismatches = [];
  const rootPkg = JSON.parse(readFileSync(join(repoRoot, "package.json"), "utf8"));
  if (rootPkg.version !== expectedVersion) {
    mismatches.push(`package.json has ${rootPkg.version}, expected ${expectedVersion}`);
  }
  for (const pkg of discoverPublishablePackages(repoRoot)) {
    if (pkg.version !== expectedVersion) {
      mismatches.push(`${pkg.relativePath}/package.json has ${pkg.version}, expected ${expectedVersion}`);
    }
  }
  const vscodePkgPath = join(repoRoot, "packages", "editor-vscode", "package.json");
  if (existsSync(vscodePkgPath)) {
    const vscodePkg = JSON.parse(readFileSync(vscodePkgPath, "utf8"));
    if (vscodePkg.version !== expectedVersion) {
      mismatches.push(`packages/editor-vscode/package.json has ${vscodePkg.version}, expected ${expectedVersion}`);
    }
  }
  const cargoToml = readFileSync(join(repoRoot, "Cargo.toml"), "utf8");
  const cargoMatch = cargoToml.match(/\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m);
  if (!cargoMatch || cargoMatch[1] !== expectedVersion) {
    mismatches.push(
      `Cargo.toml [workspace.package].version has ${cargoMatch?.[1] ?? "<missing>"}, expected ${expectedVersion}`,
    );
  }
  const plist = readFileSync(join(repoRoot, "apps", "preview", "Info.plist"), "utf8");
  const plistMatch = plist.match(/<key>CFBundleShortVersionString<\/key>\s*<string>([^<]+)<\/string>/);
  if (!plistMatch || plistMatch[1] !== expectedVersion) {
    mismatches.push(`apps/preview/Info.plist has ${plistMatch?.[1] ?? "<missing>"}, expected ${expectedVersion}`);
  }
  if (mismatches.length > 0) {
    throw new Error(`Version mismatch for ${expectedVersion}:\n- ${mismatches.join("\n- ")}`);
  }
}

export function bumpWorkspaceVersion(nextVersion, repoRoot = REPO_ROOT) {
  const semverPattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$/;
  if (!semverPattern.test(nextVersion)) {
    throw new Error(`Invalid semver version: ${nextVersion}`);
  }
  const updateJsonVersion = (filePath) => {
    const data = JSON.parse(readFileSync(filePath, "utf8"));
    data.version = nextVersion;
    writeFileSync(filePath, `${JSON.stringify(data, null, 2)}\n`);
  };

  updateJsonVersion(join(repoRoot, "package.json"));
  const napiPkg = join(repoRoot, "crates", "napi", "package.json");
  if (existsSync(napiPkg)) updateJsonVersion(napiPkg);
  for (const dir of readdirSync(join(repoRoot, "packages"), { withFileTypes: true })) {
    if (!dir.isDirectory()) continue;
    const pkgPath = join(repoRoot, "packages", dir.name, "package.json");
    if (existsSync(pkgPath)) updateJsonVersion(pkgPath);
  }

  const cargoPath = join(repoRoot, "Cargo.toml");
  const cargoText = readFileSync(cargoPath, "utf8");
  const updatedCargo = cargoText.replace(
    /(\[workspace\.package\][\s\S]*?^version\s*=\s*")[^"]+(")/m,
    `$1${nextVersion}$2`,
  );
  writeFileSync(cargoPath, updatedCargo);

  const cratesDir = join(repoRoot, "crates");
  for (const entry of readdirSync(cratesDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const crateToml = join(cratesDir, entry.name, "Cargo.toml");
    if (!existsSync(crateToml)) continue;
    const content = readFileSync(crateToml, "utf8");
    const nextContent = content.replace(
      /(oxitone(?:-[a-z0-9-]+)?\s*=\s*\{\s*version\s*=\s*")[^"]+("\s*,\s*path\s*=)/g,
      `$1${nextVersion}$2`,
    );
    if (nextContent !== content) writeFileSync(crateToml, nextContent);
  }

  const plistPath = join(repoRoot, "apps", "preview", "Info.plist");
  const plist = readFileSync(plistPath, "utf8");
  writeFileSync(
    plistPath,
    plist.replace(/(<key>CFBundleShortVersionString<\/key>\s*<string>)[^<]+(<\/string>)/, `$1${nextVersion}$2`),
  );
}
