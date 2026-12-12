import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readdirSync, renameSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const packageDir = join(here, "..");
const repoRoot = join(packageDir, "..", "..");
const crateDir = join(repoRoot, "crates", "napi");
const napiBin = join(repoRoot, "node_modules", ".bin", process.platform === "win32" ? "napi.cmd" : "napi");

execFileSync(napiBin, ["build", "--platform", "--release"], {
  cwd: crateDir,
  stdio: "inherit",
});

// In-place writes invalidate signed code pages already mapped by DAW sessions on macOS.
// Publish each complete file on a new inode, leaving existing readers on the old one.
const stage = mkdtempSync(join(packageDir, ".native-build-"));
try {
  for (const entry of readdirSync(crateDir)) {
    if (entry.endsWith(".node") || entry === "index.js" || entry === "index.d.ts") {
      const staged = join(stage, entry);
      copyFileSync(join(crateDir, entry), staged);
      renameSync(staged, join(packageDir, entry));
    }
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}
