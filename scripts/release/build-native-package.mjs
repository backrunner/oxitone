// Stage and verify @oxitone/native-darwin-<arch> on its matching macOS runner.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, readFileSync, renameSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { writeCargoLicenseNotices } from "./license-notices.mjs";
import { signMacPath } from "./sign-macos.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const arch = process.argv[2];
assert.ok(["arm64", "x64"].includes(arch), "expected arm64 or x64");
const check = process.argv.includes("--check");
const reuse = process.argv.includes("--reuse");

if (process.platform !== "darwin" || process.arch !== arch) {
  if (check) throw new Error(`Pack @oxitone/native-darwin-${arch} on its matching macOS runner`);
  console.log(`Skipping native package for darwin-${arch} on ${process.platform}-${process.arch}`);
  process.exit(0);
}

const filename = `oxitone-native.darwin-${arch}.node`;
const packageRoot = join(root, "packages", `native-darwin-${arch}`);
const output = join(packageRoot, filename);
const generated = join(root, "packages", "native-generated", filename);

if (!check) {
  if (!reuse || !existsSync(generated)) {
    execFileSync("pnpm", ["--filter", "@oxitone/native-generated", "run", "build"], {
      cwd: root,
      stdio: "inherit",
    });
  }
  assert.ok(existsSync(generated), `missing generated native binding: ${generated}`);
  const temporary = `${output}.${process.pid}.tmp`;
  try {
    copyFileSync(generated, temporary);
    chmodSync(temporary, 0o755);
    renameSync(temporary, output);
  } finally {
    rmSync(temporary, { force: true });
  }
  signMacPath(output);
  writeCargoLicenseNotices({
    repoRoot: root,
    crateName: "oxitone-napi",
    destination: join(packageRoot, "LICENSES"),
  });
}

assert.ok(existsSync(output), `missing native binding: ${output}`);
assert.ok(statSync(output).size > 0, "native binding must be non-empty");
const machine = execFileSync("lipo", ["-archs", output], { encoding: "utf8" }).trim();
assert.equal(machine, arch === "arm64" ? "arm64" : "x86_64");
assert.ok(readFileSync(join(packageRoot, "LICENSES", "dependencies.json")).length > 0);
console.log(`Native engine package ready: darwin-${arch}`);
