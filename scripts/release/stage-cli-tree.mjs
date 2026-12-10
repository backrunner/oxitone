import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const WORKSPACE_CLI_DEPS = [
  ["oxitone", "sdk"],
  ["@oxitone/core", "core"],
  ["@oxitone/mcp", "mcp"],
  ["@oxitone/native", "native"],
  ["@oxitone/native-generated", "native-generated"],
  ["@oxitone/oxp", "oxp"],
  ["@oxitone/protocol", "protocol"],
  ["@oxitone/samples", "samples"],
  ["@oxitone/soundpacks", "soundpacks"],
  ["@oxitone/vst3", "vst3"],
];

const WORKSPACE_NAMES = new Set(["@oxitone/cli", ...WORKSPACE_CLI_DEPS.map(([name]) => name)]);
const SKIPPED_PLATFORM_PREFIXES = ["@oxitone/native-darwin-", "@oxitone/preview-darwin-", "@oxitone/vst3-host-darwin-"];

function extractPackedPackage(repoRoot, packageDir, destination, packDir) {
  mkdirSync(destination, { recursive: true });
  const archive = join(packDir, `${Date.now()}-${Math.random().toString(36).slice(2)}.tgz`);
  execFileSync("pnpm", ["-C", packageDir, "pack", "--out", archive], { cwd: repoRoot, stdio: "pipe" });
  execFileSync("tar", ["-xzf", archive, "--strip-components=1", "-C", destination]);
  rmSync(archive, { force: true });
}

function resolveDepPackageJson(fromPkgJson, depName) {
  const req = createRequire(fromPkgJson);
  try {
    return realpathSync(req.resolve(`${depName}/package.json`));
  } catch {
    // Fallback for packages whose `exports` hides `./package.json`.
    let current = dirname(realpathSync(req.resolve(depName)));
    while (true) {
      const candidate = join(current, "package.json");
      if (existsSync(candidate)) {
        const meta = JSON.parse(readFileSync(candidate, "utf8"));
        if (meta.name === depName) return candidate;
      }
      const parent = dirname(current);
      if (parent === current) return undefined;
      current = parent;
    }
  }
}

/**
 * Stage `@oxitone/cli` plus all packed workspace packages and locked production
 * runtime dependencies into `cliDir` without mutating the workspace `node_modules`.
 */
export function stageCliTree(repoRoot, cliDir, targetArch) {
  const packDir = mkdtempSync(join(tmpdir(), "oxitone-pack-stage-"));
  try {
    extractPackedPackage(repoRoot, join(repoRoot, "packages", "cli"), cliDir, packDir);
    const rootNodeModules = join(cliDir, "node_modules");
    mkdirSync(rootNodeModules, { recursive: true });

    const rootsToWalk = [join(repoRoot, "packages", "cli", "package.json")];
    for (const [name, dir] of WORKSPACE_CLI_DEPS) {
      const srcDir = join(repoRoot, "packages", dir);
      extractPackedPackage(repoRoot, srcDir, join(rootNodeModules, name), packDir);
      rootsToWalk.push(join(srcDir, "package.json"));
    }

    const hoistedByName = new Map();
    const copiedDirs = new Set();

    const walk = (pkgJsonPath, destNodeModules) => {
      const pkg = JSON.parse(readFileSync(pkgJsonPath, "utf8"));
      const deps = [
        ...Object.keys(pkg.dependencies ?? {}).map((name) => ({ name, optional: false })),
        ...Object.keys(pkg.optionalDependencies ?? {}).map((name) => ({ name, optional: true })),
      ];
      for (const { name, optional } of deps) {
        if (WORKSPACE_NAMES.has(name)) continue;
        if (SKIPPED_PLATFORM_PREFIXES.some((prefix) => name.startsWith(prefix))) continue;

        let depPkgJson;
        try {
          depPkgJson = resolveDepPackageJson(pkgJsonPath, name);
        } catch {
          if (optional) continue;
          throw new Error(`Unable to resolve production dependency ${name} from ${pkgJsonPath}`);
        }
        if (!depPkgJson) {
          if (optional) continue;
          throw new Error(`Unable to locate package.json for ${name} from ${pkgJsonPath}`);
        }

        const depMeta = JSON.parse(readFileSync(depPkgJson, "utf8"));
        if (Array.isArray(depMeta.os) && !depMeta.os.includes("darwin")) continue;
        if (Array.isArray(depMeta.cpu) && !depMeta.cpu.includes(targetArch)) continue;

        const srcDir = dirname(depPkgJson);
        const existingRoot = hoistedByName.get(name);
        let targetDir;
        if (!existingRoot || existingRoot === srcDir) {
          hoistedByName.set(name, srcDir);
          targetDir = join(rootNodeModules, name);
        } else {
          targetDir = join(destNodeModules, name);
        }

        const copyKey = `${targetDir}::${srcDir}`;
        if (copiedDirs.has(copyKey)) continue;
        copiedDirs.add(copyKey);

        mkdirSync(dirname(targetDir), { recursive: true });
        cpSync(srcDir, targetDir, {
          recursive: true,
          dereference: true,
          filter: (src) => src === srcDir || !src.endsWith("/node_modules"),
        });
        walk(depPkgJson, join(targetDir, "node_modules"));
      }
    };

    for (const rootPkgJson of rootsToWalk) {
      walk(rootPkgJson, rootNodeModules);
    }
  } finally {
    rmSync(packDir, { recursive: true, force: true });
  }
}
