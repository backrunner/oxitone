// Stage and verify @oxitone/preview-darwin-<arch> on its matching macOS runner.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, readFileSync, renameSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { writeCargoLicenseNotices } from "./license-notices.mjs";
import { signMacPath } from "./sign-macos.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const arch = process.argv[2];
assert.ok(["arm64", "x64"].includes(arch), "expected arm64 or x64");
const check = process.argv.includes("--check");
const reuse = process.argv.includes("--reuse");
const notarize = process.argv.includes("--notarize");

if (process.platform !== "darwin" || process.arch !== arch) {
  if (check) throw new Error(`Pack @oxitone/preview-darwin-${arch} on its matching macOS runner`);
  console.log(`Skipping preview package for darwin-${arch} on ${process.platform}-${process.arch}`);
  process.exit(0);
}

const packageRoot = join(root, "packages", `preview-darwin-${arch}`);
const targetApp = join(packageRoot, "Oxitone Preview.app");
const targetExecutable = join(targetApp, "Contents", "MacOS", "oxitone-preview");
const builtApp = join(root, "target", "release", "Oxitone Preview.app");
const builtExecutable = join(builtApp, "Contents", "MacOS", "oxitone-preview");

if (!check) {
  if (!reuse || !existsSync(builtExecutable)) {
    execFileSync(process.execPath, [join(root, "scripts", "build-preview.mjs")], {
      cwd: root,
      stdio: "inherit",
    });
  }
  assert.ok(existsSync(builtExecutable), `missing built preview bundle: ${builtApp}`);
  const temporary = `${targetApp}.${process.pid}.tmp`;
  try {
    rmSync(temporary, { recursive: true, force: true });
    cpSync(builtApp, temporary, { recursive: true });
    chmodSync(join(temporary, "Contents", "MacOS", "oxitone-preview"), 0o755);
    rmSync(targetApp, { recursive: true, force: true });
    renameSync(temporary, targetApp);
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
  signMacPath(targetApp, { notarize });
  writeCargoLicenseNotices({
    repoRoot: root,
    crateName: "oxitone-preview",
    destination: join(packageRoot, "LICENSES"),
  });
}

assert.ok(existsSync(targetExecutable), `missing preview executable: ${targetExecutable}`);
assert.ok(statSync(targetExecutable).mode & 0o111, "preview executable must be executable");
const machine = execFileSync("lipo", ["-archs", targetExecutable], { encoding: "utf8" }).trim();
assert.equal(machine, arch === "arm64" ? "arm64" : "x86_64");
assert.ok(readFileSync(join(packageRoot, "LICENSES", "dependencies.json")).length > 0);
console.log(`Preview app package ready: darwin-${arch}`);
