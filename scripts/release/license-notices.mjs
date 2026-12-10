import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

/** Collect root MPL-2.0 license plus reachable Cargo crate license files into `destination`. */
export function writeCargoLicenseNotices({ repoRoot, crateName, destination, extraFeatures = [] }) {
  rmSync(destination, { recursive: true, force: true });
  mkdirSync(destination, { recursive: true });
  copyFileSync(join(repoRoot, "LICENSE"), join(destination, "Oxitone-MPL-2.0.txt"));

  const args = ["metadata", "--format-version", "1", "--locked"];
  if (extraFeatures.length > 0) args.push("--features", extraFeatures.join(","));
  const metadata = JSON.parse(
    execFileSync("cargo", args, {
      cwd: repoRoot,
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
    }),
  );
  const rootPkg = metadata.packages.find((pkg) => pkg.name === crateName);
  if (!rootPkg) throw new Error(`Cargo crate not found in metadata: ${crateName}`);

  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const reachable = new Set();
  const visit = (id) => {
    if (reachable.has(id)) return;
    reachable.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      if (dep.dep_kinds.some((kind) => kind.kind !== "dev")) visit(dep.pkg);
    }
  };
  visit(rootPkg.id);

  const packages = metadata.packages
    .filter((pkg) => reachable.has(pkg.id))
    .sort((a, b) => `${a.name}@${a.version}`.localeCompare(`${b.name}@${b.version}`));
  const notices = packages.map((pkg) => ({
    name: pkg.name,
    version: pkg.version,
    license: pkg.license,
    repository: pkg.repository,
  }));

  for (const pkg of packages) {
    const directory = dirname(pkg.manifest_path);
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      if (!entry.isFile() || !/^(license|copying|notice)([.-]|$)/i.test(entry.name)) continue;
      const targetDir = join(destination, `${pkg.name}-${pkg.version}`);
      mkdirSync(targetDir, { recursive: true });
      copyFileSync(join(directory, entry.name), join(targetDir, entry.name));
    }
  }
  writeFileSync(join(destination, "dependencies.json"), `${JSON.stringify(notices, null, 2)}\n`);
}
